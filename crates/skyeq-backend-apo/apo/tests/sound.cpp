#include <windows.h>
#include <audioclient.h>
#include <mmdeviceapi.h>
#include <mmreg.h>
#include <propidl.h>
#include <propsys.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <string>
#include <thread>
#include <vector>

#include "skyeq.h"

namespace {

const PROPERTYKEY kFriendlyName = {{0xa45c254e, 0xdf1c, 0x4efd, {0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0}}, 14};
const double kTone = 1000.0;
const double kTurn = 6.283185307179586;

void must(HRESULT hr, const char* what)
{
    if (FAILED(hr)) {
        std::printf("FAIL: %s: 0x%08lx\n", what, static_cast<unsigned long>(hr));
        std::exit(2);
    }
}

IMMDevice* cable(IMMDeviceEnumerator* all, EDataFlow flow)
{
    IMMDeviceCollection* list = nullptr;
    must(all->EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE, &list), "list outputs");
    UINT count = 0;
    list->GetCount(&count);
    for (UINT i = 0; i < count; ++i) {
        IMMDevice* device = nullptr;
        IPropertyStore* store = nullptr;
        PROPVARIANT name;
        PropVariantInit(&name);
        must(list->Item(i, &device), "output");
        must(device->OpenPropertyStore(STGM_READ, &store), "output properties");
        store->GetValue(kFriendlyName, &name);
        std::wstring text = name.vt == VT_LPWSTR ? name.pwszVal : L"";
        std::printf("%s: %ls\n", flow == eRender ? "output" : "input", text.c_str());
        PropVariantClear(&name);
        store->Release();
        if (text.find(L"VB-Audio") != std::wstring::npos) {
            list->Release();
            return device;
        }
        device->Release();
    }
    list->Release();
    return nullptr;
}

struct Stream {
    IAudioClient* client = nullptr;
    WAVEFORMATEX* format = nullptr;
    UINT32 frames = 0;
};

Stream open(IMMDevice* device, const char* what)
{
    Stream s;
    must(device->Activate(__uuidof(IAudioClient), CLSCTX_ALL, nullptr, reinterpret_cast<void**>(&s.client)), what);
    must(s.client->GetMixFormat(&s.format), "mix format");
    must(s.client->Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2000000, 0, s.format, nullptr), "open stream");
    must(s.client->GetBufferSize(&s.frames), "buffer size");
    std::printf("%s: %lu Hz, %u channels, %u bits\n", what, s.format->nSamplesPerSec, s.format->nChannels,
                s.format->wBitsPerSample);
    return s;
}

std::atomic<bool> gStop{false};
std::atomic<bool> gTake{false};
std::atomic<skyeq_shared*> gBeats{nullptr};
std::vector<float> gTaken;

void play(Stream s)
{
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    IAudioRenderClient* out = nullptr;
    must(s.client->GetService(__uuidof(IAudioRenderClient), reinterpret_cast<void**>(&out)), "render");
    double at = 0.0;
    must(s.client->Start(), "start playing");
    while (!gStop) {
        UINT32 full = 0;
        s.client->GetCurrentPadding(&full);
        UINT32 n = s.frames - full;
        BYTE* data = nullptr;
        if (n && SUCCEEDED(out->GetBuffer(n, &data))) {
            auto* x = reinterpret_cast<float*>(data);
            for (UINT32 i = 0; i < n; ++i) {
                float v = static_cast<float>(0.2 * std::sin(at));
                at = std::fmod(at + kTurn * kTone / s.format->nSamplesPerSec, kTurn);
                for (WORD c = 0; c < s.format->nChannels; ++c) {
                    *x++ = v;
                }
            }
            out->ReleaseBuffer(n, 0);
        }
        if (skyeq_shared* shared = gBeats) {
            InterlockedIncrement(reinterpret_cast<volatile LONG*>(&shared->beat));
        }
        Sleep(20);
    }
    s.client->Stop();
}

void take(Stream s)
{
    CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    IAudioCaptureClient* in = nullptr;
    must(s.client->GetService(__uuidof(IAudioCaptureClient), reinterpret_cast<void**>(&in)), "capture");
    must(s.client->Start(), "start recording");
    while (!gStop) {
        UINT32 n = 0;
        while (SUCCEEDED(in->GetNextPacketSize(&n)) && n) {
            BYTE* data = nullptr;
            DWORD flags = 0;
            if (FAILED(in->GetBuffer(&data, &n, &flags, nullptr, nullptr))) {
                break;
            }
            for (UINT32 i = 0; gTake && i < n; ++i) {
                bool silent = (flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0;
                gTaken.push_back(silent ? 0.0f : reinterpret_cast<float*>(data)[i * s.format->nChannels]);
            }
            in->ReleaseBuffer(n);
        }
        Sleep(10);
    }
    s.client->Stop();
}

double level(DWORD rate)
{
    gTaken.clear();
    gTake = true;
    Sleep(1500);
    gTake = false;
    Sleep(50);
    size_t block = rate / 100;
    std::vector<double> levels;
    for (size_t from = 0; from + block <= gTaken.size(); from += block) {
        double re = 0.0;
        double im = 0.0;
        for (size_t i = 0; i < block; ++i) {
            double turn = kTurn * kTone * static_cast<double>(i) / rate;
            re += gTaken[from + i] * std::cos(turn);
            im += gTaken[from + i] * std::sin(turn);
        }
        levels.push_back(2.0 * std::sqrt(re * re + im * im) / static_cast<double>(block));
    }
    if (levels.empty()) {
        return -180.0;
    }
    auto middle = levels.begin() + static_cast<std::ptrdiff_t>(levels.size() / 2);
    std::nth_element(levels.begin(), middle, levels.end());
    return 20.0 * std::log10(*middle + 1e-9);
}

void send(skyeq_shared* shared, bool on, double gain)
{
    skyeq_params p{};
    p.abi_version = SKYEQ_ABI_VERSION;
    p.max_boost_db = 6.0;
    p.long_term_dbfs = -10.0;
    p.long_term_seconds = 60.0;
    p.bass_corner_hz = 100.0;
    p.bands[0] = {SKYEQ_BAND_BELL, kTone, gain, 1.0};
    uint32_t odd = shared->sequence | 1;
    shared->sequence = odd;
    MemoryBarrier();
    std::memcpy(&shared->params, &p, sizeof(p));
    shared->enabled = on ? 1 : 0;
    MemoryBarrier();
    shared->sequence = odd + 1;
}

}

int main(int argc, char** argv)
{
    bool listen = argc < 2 || std::strcmp(argv[1], "play") != 0;
    bool app = argc > 1 && std::strcmp(argv[1], "app") == 0;
    std::setvbuf(stdout, nullptr, _IONBF, 0);
    must(CoInitializeEx(nullptr, COINIT_MULTITHREADED), "COM");
    IMMDeviceEnumerator* all = nullptr;
    must(CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator),
                          reinterpret_cast<void**>(&all)),
         "audio devices");
    IMMDevice* output = cable(all, eRender);
    IMMDevice* input = cable(all, eCapture);
    if (!output || !input) {
        std::printf("FAIL: no virtual cable on this machine\n");
        return 3;
    }
    Stream playing = open(output, "playing to");
    Stream taking = listen ? open(input, "recording from") : Stream{};
    std::thread a(play, playing);
    std::thread b;
    if (listen) {
        b = std::thread(take, taking);
    }
    DWORD rate = listen ? taking.format->nSamplesPerSec : 0;
    Sleep(1500);
    double before = listen ? level(rate) : 0.0;
    std::printf("tone, SkyEQ off: %.2f dBFS\n", before);
    HANDLE map = OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, SKYEQ_SHARED_NAME);
    DWORD why = map ? 0 : GetLastError();
    auto* shared = map ? static_cast<skyeq_shared*>(MapViewOfFile(map, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 0)) : nullptr;
    gBeats = app ? nullptr : shared;
    int result = 0;
    if (app) {
        skyeq_shared none{};
        const skyeq_shared* now = shared ? shared : &none;
        uint32_t heard = now->heard;
        uint32_t beats = now->beat;
        Sleep(1000);
        std::printf("level %.2f dBFS, enabled %u, state %u, beats %u, buffers %u\n", before, now->enabled, now->state,
                    now->beat - beats, now->heard - heard);
    } else if (before < -60.0) {
        std::printf("FAIL: the cable carries no sound\n");
        result = 4;
    } else if (!shared) {
        std::printf("FAIL: Windows did not run SkyEQ's effect (error %lu)\n", why);
        result = 5;
    } else if (!listen) {
        uint32_t first = shared->heard;
        send(shared, true, -12.0);
        Sleep(1000);
        uint32_t heard = shared->heard - first;
        send(shared, false, -12.0);
        std::printf("buffers through the effect: %u, state %u\n", heard, shared->state);
        if (heard == 0 || shared->state != SKYEQ_EFFECT_READY) {
            std::printf("FAIL: the effect did not take the sound\n");
            result = 6;
        }
    } else {
        send(shared, true, -12.0);
        Sleep(800);
        double on = level(rate);
        uint32_t heard = shared->heard;
        send(shared, false, -12.0);
        Sleep(500);
        double off = level(rate);
        send(shared, true, -12.0);
        gBeats = nullptr;
        Sleep(4000);
        double gone = level(rate);
        std::printf("tone, SkyEQ on with -12 dB at 1 kHz: %.2f dBFS (%.2f dB)\n", on, on - before);
        std::printf("tone, SkyEQ off again: %.2f dBFS (%.2f dB)\n", off, off - before);
        std::printf("tone, SkyEQ ended without a word: %.2f dBFS (%.2f dB)\n", gone, gone - before);
        std::printf("buffers through the effect: %u, channels %u, driver's own effects inside: %u\n", heard,
                    shared->channels, shared->hosted);
        if (std::fabs(on - before + 12.0) > 0.5 || std::fabs(off - before) > 0.2 || std::fabs(gone - before) > 0.2) {
            std::printf("FAIL: the equalizer did not change the sound as set\n");
            result = 6;
        }
    }
    gStop = true;
    a.join();
    if (listen) {
        b.join();
    }
    std::printf(result ? "" : "PASS: Windows' own audio engine plays through SkyEQ\n");
    return result;
}
