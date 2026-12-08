/// SkyEQ's door to Core Audio (card R-13), compiled by the command-line
/// tools' clang (D37). It holds only what Rust cannot reach without
/// Objective-C or long property plumbing:
///
/// - the outputs and inputs, and the default ones;
/// - the system-wide stream: a process tap of every app playing to one output
///   (SkyEQ left out), muted while SkyEQ reads it, in a private aggregate
///   device whose IOProc hands each block to Rust and plays the result;
/// - Listen and Measure's streams, through Apple's output unit, which converts
///   the rate;
/// - the microphone, through the same unit.
///
/// Every block reaches Rust as interleaved stereo `float`, at most `CHUNK`
/// frames at a time. Nothing here allocates on the audio thread.

#import <AudioToolbox/AudioToolbox.h>
#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#import <CoreAudio/CoreAudio.h>
#import <Foundation/Foundation.h>
#include <math.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define CHUNK 4096
#define TEXT 256

/// The prefix of SkyEQ's own aggregate devices, never listed as outputs.
static NSString *const OWN = @"skyeq.";

/// Hands Rust `frames` frames of interleaved stereo to process or fill in
/// place, or to read.
typedef void (*skyeq_ca_fill)(void *ctx, float *stereo, uint32_t frames);

/// An output or input, as the window lists it.
typedef struct skyeq_ca_device {
    uint32_t id;
    uint32_t transport;
    uint32_t source;
    uint32_t channels;
    double rate;
    char uid[TEXT];
    char name[TEXT];
} skyeq_ca_device;

/// One running stream.
typedef struct skyeq_ca_stream {
    AudioObjectID device;
    AudioObjectID aggregate;
    AudioObjectID tap;
    AudioDeviceIOProcID proc;
    AudioUnit unit;
    int listening;
    uint32_t tap_first;
    skyeq_ca_fill fill;
    void *ctx;
    _Atomic uint32_t overloads;
    _Atomic uint64_t heard;
    float scratch[CHUNK * 2];
} skyeq_ca_stream;

/// Writes `text` into the caller's buffer `why`.
static void say(char *why, int32_t len, NSString *text) {
    if (why != NULL && len > 0) {
        strlcpy(why, text.UTF8String, (size_t)len);
    }
}

/// A property's address on the main element.
static AudioObjectPropertyAddress at(AudioObjectPropertySelector sel, AudioObjectPropertyScope scope) {
    AudioObjectPropertyAddress a = {sel, scope, kAudioObjectPropertyElementMain};
    return a;
}

/// Reads a fixed-size property; false if the object does not have it.
static int get(AudioObjectID obj, AudioObjectPropertySelector sel, AudioObjectPropertyScope scope, UInt32 size, void *out) {
    AudioObjectPropertyAddress a = at(sel, scope);
    return AudioObjectGetPropertyData(obj, &a, 0, NULL, &size, out) == noErr;
}

/// A string property, or an empty string.
static NSString *text_of(AudioObjectID obj, AudioObjectPropertySelector sel) {
    CFStringRef s = NULL;
    if (!get(obj, sel, kAudioObjectPropertyScopeGlobal, sizeof s, &s) || s == NULL) {
        return @"";
    }
    return (__bridge_transfer NSString *)s;
}

/// The channels a device has in `scope`.
static uint32_t channels_of(AudioObjectID dev, AudioObjectPropertyScope scope) {
    AudioObjectPropertyAddress a = at(kAudioDevicePropertyStreamConfiguration, scope);
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(dev, &a, 0, NULL, &size) != noErr || size == 0) {
        return 0;
    }
    AudioBufferList *list = malloc(size);
    if (list == NULL) {
        return 0;
    }
    uint32_t n = 0;
    if (AudioObjectGetPropertyData(dev, &a, 0, NULL, &size, list) == noErr) {
        for (UInt32 i = 0; i < list->mNumberBuffers; i++) {
            n += list->mBuffers[i].mNumberChannels;
        }
    }
    free(list);
    return n;
}

/// The streams a device has in `scope`.
static uint32_t streams_of(AudioObjectID dev, AudioObjectPropertyScope scope) {
    AudioObjectPropertyAddress a = at(kAudioDevicePropertyStreams, scope);
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(dev, &a, 0, NULL, &size) != noErr) {
        return 0;
    }
    return size / sizeof(AudioStreamID);
}

/// The device with this UID, or `kAudioObjectUnknown`.
static AudioObjectID device_of(NSString *uid) {
    AudioObjectID dev = kAudioObjectUnknown;
    CFStringRef key = (__bridge CFStringRef)uid;
    AudioObjectPropertyAddress a = at(kAudioHardwarePropertyTranslateUIDToDevice, kAudioObjectPropertyScopeGlobal);
    UInt32 size = sizeof dev;
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &a, sizeof key, &key, &size, &dev) != noErr) {
        return kAudioObjectUnknown;
    }
    return dev;
}

/// Lists the outputs (`output` = 1) or inputs (0) into `list`, at most
/// `max`; returns how many there are.
int32_t skyeq_ca_devices(int32_t output, skyeq_ca_device *list, int32_t max) {
    @autoreleasepool {
        AudioObjectPropertyAddress a = at(kAudioHardwarePropertyDevices, kAudioObjectPropertyScopeGlobal);
        UInt32 size = 0;
        if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &a, 0, NULL, &size) != noErr || size == 0) {
            return 0;
        }
        AudioObjectID *ids = malloc(size);
        if (ids == NULL) {
            return 0;
        }
        if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &a, 0, NULL, &size, ids) != noErr) {
            free(ids);
            return 0;
        }
        AudioObjectPropertyScope scope = output ? kAudioObjectPropertyScopeOutput : kAudioObjectPropertyScopeInput;
        int32_t n = 0;
        for (UInt32 i = 0; i < size / sizeof(AudioObjectID) && n < max; i++) {
            uint32_t ch = channels_of(ids[i], scope);
            NSString *uid = text_of(ids[i], kAudioDevicePropertyDeviceUID);
            if (ch == 0 || uid.length == 0 || [uid hasPrefix:OWN]) {
                continue;
            }
            skyeq_ca_device *d = &list[n++];
            memset(d, 0, sizeof *d);
            d->id = ids[i];
            d->channels = ch;
            get(ids[i], kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal, sizeof d->transport, &d->transport);
            get(ids[i], kAudioDevicePropertyDataSource, scope, sizeof d->source, &d->source);
            get(ids[i], kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal, sizeof d->rate, &d->rate);
            strlcpy(d->uid, uid.UTF8String, TEXT);
            strlcpy(d->name, text_of(ids[i], kAudioObjectPropertyName).UTF8String, TEXT);
        }
        free(ids);
        return n;
    }
}

/// The default output (`output` = 1) or input (0), or 0.
uint32_t skyeq_ca_default(int32_t output) {
    AudioObjectID dev = kAudioObjectUnknown;
    AudioObjectPropertySelector sel = output ? kAudioHardwarePropertyDefaultOutputDevice : kAudioHardwarePropertyDefaultInputDevice;
    get(kAudioObjectSystemObject, sel, kAudioObjectPropertyScopeGlobal, sizeof dev, &dev);
    return dev;
}

/// Makes the output with this UID the system's default output; 1 if it is.
int32_t skyeq_ca_set_default_output(const char *uid) {
    @autoreleasepool {
        AudioObjectID dev = device_of([NSString stringWithUTF8String:uid]);
        if (dev == kAudioObjectUnknown) {
            return 0;
        }
        AudioObjectPropertyAddress a = at(kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal);
        return AudioObjectSetPropertyData(kAudioObjectSystemObject, &a, 0, NULL, sizeof dev, &dev) == noErr;
    }
}

/// 1 if this macOS has process taps (14.2 and later).
int32_t skyeq_ca_taps(void) {
    if (@available(macOS 14.2, *)) {
        return 1;
    }
    return 0;
}

/// 1 if another process plays sound now.
int32_t skyeq_ca_others_playing(void) {
    AudioObjectPropertyAddress a = at(kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyScopeGlobal);
    UInt32 size = 0;
    if (AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &a, 0, NULL, &size) != noErr || size == 0) {
        return 0;
    }
    AudioObjectID *ids = malloc(size);
    if (ids == NULL) {
        return 0;
    }
    int32_t playing = 0;
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &a, 0, NULL, &size, ids) == noErr) {
        pid_t me = getpid();
        for (UInt32 i = 0; i < size / sizeof(AudioObjectID) && !playing; i++) {
            pid_t pid = 0;
            UInt32 running = 0;
            get(ids[i], kAudioProcessPropertyPID, kAudioObjectPropertyScopeGlobal, sizeof pid, &pid);
            get(ids[i], kAudioProcessPropertyIsRunningOutput, kAudioObjectPropertyScopeGlobal, sizeof running, &running);
            playing = pid != me && running != 0;
        }
    }
    free(ids);
    return playing;
}

/// Frames in the first buffer of `list`.
static UInt32 frames_of(const AudioBufferList *list) {
    if (list == NULL || list->mNumberBuffers == 0 || list->mBuffers[0].mNumberChannels == 0) {
        return 0;
    }
    return list->mBuffers[0].mDataByteSize / (list->mBuffers[0].mNumberChannels * sizeof(float));
}

/// Copies `n` frames from `from` onwards of `list`'s buffers, starting at
/// buffer `first`, into `st` as stereo: a mono pair of buffers as left and
/// right, one mono buffer on both sides, more channels by their first two.
static void gather(const AudioBufferList *list, UInt32 first, UInt32 from, UInt32 n, float *st) {
    memset(st, 0, n * 2 * sizeof(float));
    if (list == NULL || first >= list->mNumberBuffers) {
        return;
    }
    const AudioBuffer *b = &list->mBuffers[first];
    const float *d = b->mData;
    UInt32 ch = b->mNumberChannels;
    if (d == NULL || ch == 0) {
        return;
    }
    UInt32 have = b->mDataByteSize / (ch * sizeof(float));
    const AudioBuffer *rb = first + 1 < list->mNumberBuffers ? &list->mBuffers[first + 1] : NULL;
    if (ch == 1 && rb != NULL && rb->mNumberChannels == 1 && rb->mData != NULL) {
        const float *r = rb->mData;
        UInt32 have_r = rb->mDataByteSize / sizeof(float);
        for (UInt32 i = 0; i < n; i++) {
            UInt32 f = from + i;
            st[2 * i] = f < have ? d[f] : 0.0f;
            st[2 * i + 1] = f < have_r ? r[f] : 0.0f;
        }
        return;
    }
    for (UInt32 i = 0; i < n && from + i < have; i++) {
        const float *frame = d + (size_t)(from + i) * ch;
        st[2 * i] = frame[0];
        st[2 * i + 1] = ch > 1 ? frame[1] : frame[0];
    }
}

/// Writes `n` stereo frames of `st` into `list` from frame `from`: left and
/// right into the first two channels (the rest silent), or their mean into
/// a mono output.
static void scatter(AudioBufferList *list, UInt32 from, UInt32 n, const float *st) {
    if (list == NULL || list->mNumberBuffers == 0) {
        return;
    }
    AudioBuffer *b = &list->mBuffers[0];
    float *d = b->mData;
    UInt32 ch = b->mNumberChannels;
    if (d == NULL || ch == 0) {
        return;
    }
    UInt32 have = b->mDataByteSize / (ch * sizeof(float));
    AudioBuffer *rb = list->mNumberBuffers > 1 ? &list->mBuffers[1] : NULL;
    if (ch == 1 && rb != NULL && rb->mNumberChannels == 1 && rb->mData != NULL) {
        float *r = rb->mData;
        UInt32 have_r = rb->mDataByteSize / sizeof(float);
        for (UInt32 i = 0; i < n; i++) {
            UInt32 f = from + i;
            if (f < have) {
                d[f] = st[2 * i];
            }
            if (f < have_r) {
                r[f] = st[2 * i + 1];
            }
        }
        return;
    }
    for (UInt32 i = 0; i < n && from + i < have; i++) {
        float *frame = d + (size_t)(from + i) * ch;
        if (ch == 1) {
            frame[0] = 0.5f * (st[2 * i] + st[2 * i + 1]);
            continue;
        }
        frame[0] = st[2 * i];
        frame[1] = st[2 * i + 1];
        for (UInt32 c = 2; c < ch; c++) {
            frame[c] = 0.0f;
        }
    }
}

/// Notes whether a block held any sound, for the silence check.
static void hear(skyeq_ca_stream *s, const float *st, UInt32 n) {
    for (UInt32 i = 0; i < 2 * n; i++) {
        if (st[i] != 0.0f) {
            atomic_fetch_add_explicit(&s->heard, 1, memory_order_relaxed);
            return;
        }
    }
}

/// The system-wide IOProc: the tap's block through Rust to the output.
static OSStatus system_io(AudioObjectID dev, const AudioTimeStamp *now, const AudioBufferList *in, const AudioTimeStamp *in_time,
                          AudioBufferList *out, const AudioTimeStamp *out_time, void *client) {
    skyeq_ca_stream *s = client;
    UInt32 frames = frames_of(out);
    for (UInt32 from = 0; from < frames; from += CHUNK) {
        UInt32 n = frames - from < CHUNK ? frames - from : CHUNK;
        gather(in, s->tap_first, from, n, s->scratch);
        hear(s, s->scratch, n);
        s->fill(s->ctx, s->scratch, n);
        scatter(out, from, n, s->scratch);
    }
    return noErr;
}

/// Counts the output's overloads: blocks it had to drop.
static OSStatus overloaded(AudioObjectID obj, UInt32 n, const AudioObjectPropertyAddress *addresses, void *client) {
    skyeq_ca_stream *s = client;
    atomic_fetch_add_explicit(&s->overloads, 1, memory_order_relaxed);
    return noErr;
}

/// Stops and frees a stream, or the parts of one that were made.
void skyeq_ca_close(skyeq_ca_stream *s) {
    if (s == NULL) {
        return;
    }
    if (s->unit != NULL) {
        AudioOutputUnitStop(s->unit);
        AudioUnitUninitialize(s->unit);
        AudioComponentInstanceDispose(s->unit);
    }
    if (s->proc != NULL) {
        AudioDeviceStop(s->device, s->proc);
        AudioDeviceDestroyIOProcID(s->device, s->proc);
    }
    if (s->listening) {
        AudioObjectPropertyAddress a = at(kAudioDeviceProcessorOverload, kAudioObjectPropertyScopeGlobal);
        AudioObjectRemovePropertyListener(s->device, &a, overloaded, s);
    }
    if (s->aggregate != kAudioObjectUnknown) {
        AudioHardwareDestroyAggregateDevice(s->aggregate);
    }
    if (s->tap != kAudioObjectUnknown) {
        if (@available(macOS 14.2, *)) {
            AudioHardwareDestroyProcessTap(s->tap);
        }
    }
    free(s);
}

/// A new, empty stream that hands its blocks to `fill`.
static skyeq_ca_stream *stream_new(skyeq_ca_fill fill, void *ctx) {
    skyeq_ca_stream *s = calloc(1, sizeof *s);
    if (s != NULL) {
        s->fill = fill;
        s->ctx = ctx;
    }
    return s;
}

/// Fails an opening: frees what was made and says why.
static skyeq_ca_stream *fail(skyeq_ca_stream *s, char *why, int32_t len, NSString *text) {
    say(why, len, text);
    skyeq_ca_close(s);
    return NULL;
}

/// Starts the system-wide stream on the output with this UID: every other
/// app's sound to it is tapped, muted while SkyEQ reads it, handed to `fill`
/// and played there. NULL, with the reason in `why`, if it cannot start.
skyeq_ca_stream *skyeq_ca_open_system(const char *uid, skyeq_ca_fill fill, void *ctx, char *why, int32_t len) {
    @autoreleasepool {
        if (@available(macOS 14.2, *)) {
            NSString *out_uid = [NSString stringWithUTF8String:uid];
            AudioObjectID dev = device_of(out_uid);
            if (dev == kAudioObjectUnknown) {
                say(why, len, @"the output is gone");
                return NULL;
            }
            pid_t pid = getpid();
            AudioObjectID me = kAudioObjectUnknown;
            AudioObjectPropertyAddress a = at(kAudioHardwarePropertyTranslatePIDToProcessObject, kAudioObjectPropertyScopeGlobal);
            UInt32 size = sizeof me;
            if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &a, sizeof pid, &pid, &size, &me) != noErr || me == kAudioObjectUnknown) {
                say(why, len, @"SkyEQ cannot leave its own sound out of the tap");
                return NULL;
            }
            skyeq_ca_stream *s = stream_new(fill, ctx);
            if (s == NULL) {
                return NULL;
            }
            CATapDescription *tap = [[CATapDescription alloc] initExcludingProcesses:@[ @(me) ] andDeviceUID:out_uid withStream:0];
            tap.name = @"SkyEQ";
            tap.UUID = [NSUUID UUID];
            tap.privateTap = YES;
            tap.muteBehavior = CATapMutedWhenTapped;
            OSStatus e = AudioHardwareCreateProcessTap(tap, &s->tap);
            if (e != noErr) {
                s->tap = kAudioObjectUnknown;
                return fail(s, why, len, [NSString stringWithFormat:@"the tap could not be made (Core Audio error %d)", (int)e]);
            }
            NSDictionary *spec = @{
                @kAudioAggregateDeviceNameKey : @"SkyEQ",
                @kAudioAggregateDeviceUIDKey : [OWN stringByAppendingString:[NSUUID UUID].UUIDString],
                @kAudioAggregateDeviceMainSubDeviceKey : out_uid,
                @kAudioAggregateDeviceIsPrivateKey : @YES,
                @kAudioAggregateDeviceIsStackedKey : @NO,
                @kAudioAggregateDeviceTapAutoStartKey : @YES,
                @kAudioAggregateDeviceSubDeviceListKey : @[ @{@kAudioSubDeviceUIDKey : out_uid} ],
                @kAudioAggregateDeviceTapListKey : @[ @{@kAudioSubTapDriftCompensationKey : @YES, @kAudioSubTapUIDKey : tap.UUID.UUIDString} ],
            };
            e = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)spec, &s->aggregate);
            if (e != noErr) {
                s->aggregate = kAudioObjectUnknown;
                return fail(s, why, len, [NSString stringWithFormat:@"the output could not be opened with the tap (Core Audio error %d)", (int)e]);
            }
            s->device = s->aggregate;
            s->tap_first = streams_of(dev, kAudioObjectPropertyScopeInput);
            e = AudioDeviceCreateIOProcID(s->aggregate, system_io, s, &s->proc);
            if (e != noErr) {
                s->proc = NULL;
                return fail(s, why, len, [NSString stringWithFormat:@"the output could not be opened (Core Audio error %d)", (int)e]);
            }
            AudioObjectPropertyAddress o = at(kAudioDeviceProcessorOverload, kAudioObjectPropertyScopeGlobal);
            s->listening = AudioObjectAddPropertyListener(s->aggregate, &o, overloaded, s) == noErr;
            e = AudioDeviceStart(s->aggregate, s->proc);
            if (e != noErr) {
                return fail(s, why, len, [NSString stringWithFormat:@"the output could not start (Core Audio error %d)", (int)e]);
            }
            return s;
        }
        say(why, len, @"system-wide sound needs macOS 14.2 or later");
        return NULL;
    }
}

/// Listen and Measure's render callback: Rust fills the unit's buffer.
static OSStatus play_render(void *client, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *ts, UInt32 bus, UInt32 frames,
                            AudioBufferList *data) {
    skyeq_ca_stream *s = client;
    if (data == NULL || data->mNumberBuffers == 0 || data->mBuffers[0].mData == NULL) {
        return noErr;
    }
    float *d = data->mBuffers[0].mData;
    UInt32 have = data->mBuffers[0].mDataByteSize / (2 * sizeof(float));
    UInt32 n = frames < have ? frames : have;
    memset(d, 0, data->mBuffers[0].mDataByteSize);
    for (UInt32 from = 0; from < n; from += CHUNK) {
        UInt32 k = n - from < CHUNK ? n - from : CHUNK;
        s->fill(s->ctx, d + (size_t)from * 2, k);
    }
    return noErr;
}

/// The microphone's callback: the unit renders the input into the scratch
/// buffer, which Rust reads.
static OSStatus record_input(void *client, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *ts, UInt32 bus, UInt32 frames,
                             AudioBufferList *unused) {
    skyeq_ca_stream *s = client;
    if (frames > CHUNK) {
        return noErr;
    }
    AudioBufferList list;
    list.mNumberBuffers = 1;
    list.mBuffers[0].mNumberChannels = 2;
    list.mBuffers[0].mDataByteSize = frames * 2 * sizeof(float);
    list.mBuffers[0].mData = s->scratch;
    if (AudioUnitRender(s->unit, flags, ts, 1, frames, &list) == noErr) {
        s->fill(s->ctx, s->scratch, frames);
    }
    return noErr;
}

/// Opens Apple's output unit, on the device with this UID or the default.
static OSStatus unit_on(skyeq_ca_stream *s, AudioObjectID dev, int input) {
    AudioComponentDescription desc = {kAudioUnitType_Output, dev == kAudioObjectUnknown && !input ? kAudioUnitSubType_DefaultOutput : kAudioUnitSubType_HALOutput,
                                      kAudioUnitManufacturer_Apple, 0, 0};
    AudioComponent c = AudioComponentFindNext(NULL, &desc);
    if (c == NULL) {
        return kAudio_ParamError;
    }
    OSStatus e = AudioComponentInstanceNew(c, &s->unit);
    if (e != noErr) {
        s->unit = NULL;
        return e;
    }
    if (input) {
        UInt32 on = 1;
        UInt32 off = 0;
        e = AudioUnitSetProperty(s->unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Input, 1, &on, sizeof on);
        if (e == noErr) {
            e = AudioUnitSetProperty(s->unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Output, 0, &off, sizeof off);
        }
    }
    if (e == noErr && dev != kAudioObjectUnknown) {
        e = AudioUnitSetProperty(s->unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &dev, sizeof dev);
    }
    return e;
}

/// Interleaved stereo `float` at `rate`.
static AudioStreamBasicDescription stereo(double rate) {
    AudioStreamBasicDescription f = {rate, kAudioFormatLinearPCM, kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked, 8, 1, 8, 2, 32, 0};
    return f;
}

/// Plays what `fill` writes, interleaved stereo at `rate`, to the output
/// with this UID, or to the default output (following it) if `uid` is
/// NULL. Apple's unit converts the rate. NULL, with the reason, if it
/// cannot start.
skyeq_ca_stream *skyeq_ca_open_play(const char *uid, double rate, skyeq_ca_fill fill, void *ctx, char *why, int32_t len) {
    @autoreleasepool {
        AudioObjectID dev = kAudioObjectUnknown;
        if (uid != NULL) {
            dev = device_of([NSString stringWithUTF8String:uid]);
            if (dev == kAudioObjectUnknown) {
                say(why, len, @"the output is gone");
                return NULL;
            }
        }
        skyeq_ca_stream *s = stream_new(fill, ctx);
        if (s == NULL) {
            return NULL;
        }
        OSStatus e = unit_on(s, dev, 0);
        AudioStreamBasicDescription f = stereo(rate);
        AURenderCallbackStruct cb = {play_render, s};
        if (e == noErr) {
            e = AudioUnitSetProperty(s->unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &f, sizeof f);
        }
        if (e == noErr) {
            e = AudioUnitSetProperty(s->unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &cb, sizeof cb);
        }
        if (e == noErr) {
            e = AudioUnitInitialize(s->unit);
        }
        if (e == noErr) {
            e = AudioOutputUnitStart(s->unit);
        }
        if (e != noErr) {
            return fail(s, why, len, [NSString stringWithFormat:@"the output could not play (Core Audio error %d)", (int)e]);
        }
        return s;
    }
}

/// Records the input with this UID, or the default input if NULL, as
/// interleaved stereo at `rate`, handing each block to `fill`. The input
/// must run at `rate`. NULL, with the reason, if it cannot start.
skyeq_ca_stream *skyeq_ca_open_record(const char *uid, double rate, skyeq_ca_fill fill, void *ctx, char *why, int32_t len) {
    @autoreleasepool {
        AudioObjectID dev = uid != NULL ? device_of([NSString stringWithUTF8String:uid]) : skyeq_ca_default(0);
        if (dev == kAudioObjectUnknown) {
            say(why, len, @"no microphone is connected");
            return NULL;
        }
        double device_rate = 0;
        get(dev, kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal, sizeof device_rate, &device_rate);
        if (fabs(device_rate - rate) > 0.5) {
            say(why, len, [NSString stringWithFormat:@"the microphone runs at %.0f Hz; set it to %.0f Hz in Audio MIDI Setup", device_rate, rate]);
            return NULL;
        }
        skyeq_ca_stream *s = stream_new(fill, ctx);
        if (s == NULL) {
            return NULL;
        }
        OSStatus e = unit_on(s, dev, 1);
        AudioStreamBasicDescription f = stereo(rate);
        AURenderCallbackStruct cb = {record_input, s};
        if (e == noErr) {
            e = AudioUnitSetProperty(s->unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 1, &f, sizeof f);
        }
        if (e == noErr) {
            e = AudioUnitSetProperty(s->unit, kAudioOutputUnitProperty_SetInputCallback, kAudioUnitScope_Global, 0, &cb, sizeof cb);
        }
        if (e == noErr) {
            e = AudioUnitInitialize(s->unit);
        }
        if (e == noErr) {
            e = AudioOutputUnitStart(s->unit);
        }
        if (e != noErr) {
            return fail(s, why, len, [NSString stringWithFormat:@"the microphone could not start (Core Audio error %d)", (int)e]);
        }
        return s;
    }
}

/// The output's overloads since the stream started.
uint32_t skyeq_ca_overloads(skyeq_ca_stream *s) {
    return s == NULL ? 0 : atomic_load_explicit(&s->overloads, memory_order_relaxed);
}

/// Blocks with any sound in them since the stream started.
uint64_t skyeq_ca_heard(skyeq_ca_stream *s) {
    return s == NULL ? 0 : atomic_load_explicit(&s->heard, memory_order_relaxed);
}
