#include <windows.h>
#include <objbase.h>
#include <mmdeviceapi.h>
#include <propidl.h>
#include <propsys.h>
#include <sddl.h>
#include <mmreg.h>
#include <audioenginebaseapo.h>

#include <atomic>
#include <cstring>
#include <new>
#include <thread>

#include "skyeq.h"

namespace {

const CLSID kClsid = {0x9e60e31f, 0xedd7, 0x4a10, {0x85, 0x9c, 0x3b, 0x87, 0x59, 0x0f, 0xa8, 0x92}};
const GUID kFloat = {0x00000003, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};
const PROPERTYKEY kChildKey = {{0x8173394b, 0x2a84, 0x4b2e, {0xa9, 0x9c, 0x1e, 0xc4, 0x00, 0xfe, 0xa6, 0x30}}, 1};

const wchar_t kAccess[] = L"D:(A;;GA;;;SY)(A;;GA;;;LS)(A;;GA;;;WR)(A;;GA;;;BA)(A;;GRGW;;;IU)(A;;GRGW;;;AU)";

std::atomic<long> gObjects{0};
std::atomic<long> gLocks{0};

bool sameFormat(IAudioMediaType* a, IAudioMediaType* b)
{
    UNCOMPRESSEDAUDIOFORMAT x{};
    UNCOMPRESSEDAUDIOFORMAT y{};
    if (FAILED(a->GetUncompressedAudioFormat(&x)) || FAILED(b->GetUncompressedAudioFormat(&y))) {
        return false;
    }
    return x.guidFormatType == y.guidFormatType && x.dwSamplesPerFrame == y.dwSamplesPerFrame
        && x.dwBytesPerSampleContainer == y.dwBytesPerSampleContainer
        && x.dwValidBitsPerSample == y.dwValidBitsPerSample && x.fFramesPerSecond == y.fFramesPerSecond;
}

HRESULT agree(IAudioMediaType* opposite, IAudioMediaType* requested, IAudioMediaType** supported)
{
    if (!requested || !supported) {
        return E_POINTER;
    }
    if (opposite && !sameFormat(opposite, requested)) {
        opposite->AddRef();
        *supported = opposite;
        return S_FALSE;
    }
    requested->AddRef();
    *supported = requested;
    return S_OK;
}

class SkyEqApo final : public IAudioProcessingObject,
                       public IAudioProcessingObjectRT,
                       public IAudioProcessingObjectConfiguration,
                       public IAudioSystemEffects2 {
public:
    struct Self final : public IUnknown {
        explicit Self(SkyEqApo& owner) : apo(owner) {}

        STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override { return apo.find(riid, ppv); }

        STDMETHODIMP_(ULONG) AddRef() override { return ++refs; }

        STDMETHODIMP_(ULONG) Release() override
        {
            ULONG left = --refs;
            if (left == 0) {
                delete &apo;
            }
            return left;
        }

        SkyEqApo& apo;
        std::atomic<ULONG> refs{1};
    };

    explicit SkyEqApo(IUnknown* around) : outer(around ? around : &self) { ++gObjects; }

    SkyEqApo(const SkyEqApo&) = delete;
    SkyEqApo& operator=(const SkyEqApo&) = delete;

    Self self{*this};

    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override { return outer->QueryInterface(riid, ppv); }

    STDMETHODIMP_(ULONG) AddRef() override { return outer->AddRef(); }

    STDMETHODIMP_(ULONG) Release() override { return outer->Release(); }

    STDMETHODIMP Reset() override
    {
        if (child) {
            child->Reset();
        }
        return S_OK;
    }

    STDMETHODIMP GetLatency(HNSTIME* time) override
    {
        if (!time) {
            return E_POINTER;
        }
        HNSTIME theirs = 0;
        if (child) {
            child->GetLatency(&theirs);
        }
        uint32_t frames = 0;
        HNSTIME mine = 0;
        if (eq && rate && skyeq_latency_frames(eq, &frames) == SKYEQ_OK) {
            mine = static_cast<HNSTIME>(frames) * 10000000 / rate;
        }
        *time = mine + theirs;
        return S_OK;
    }

    STDMETHODIMP GetRegistrationProperties(APO_REG_PROPERTIES** props) override
    {
        if (!props) {
            return E_POINTER;
        }
        auto* p = static_cast<APO_REG_PROPERTIES*>(CoTaskMemAlloc(sizeof(APO_REG_PROPERTIES)));
        if (!p) {
            return E_OUTOFMEMORY;
        }
        ZeroMemory(p, sizeof(*p));
        p->clsid = kClsid;
        p->Flags = APO_FLAG_DEFAULT;
        wcscpy_s(p->szFriendlyName, L"SkyEQ");
        wcscpy_s(p->szCopyrightInfo, L"SkyEQ contributors");
        p->u32MajorVersion = 1;
        p->u32MinorVersion = 2;
        p->u32MinInputConnections = 1;
        p->u32MaxInputConnections = 1;
        p->u32MinOutputConnections = 1;
        p->u32MaxOutputConnections = 1;
        p->u32MaxInstances = 0xffffffff;
        p->u32NumAPOInterfaces = 1;
        p->iidAPOInterfaceList[0] = __uuidof(IAudioProcessingObject);
        *props = p;
        return S_OK;
    }

    STDMETHODIMP Initialize(UINT32 size, BYTE* data) override
    {
        if (!data || size < sizeof(APOInitBaseStruct)) {
            return E_INVALIDARG;
        }
        if (size >= sizeof(APOInitSystemEffects) && !child) {
            adopt(reinterpret_cast<APOInitSystemEffects*>(data)->pAPOSystemEffectsProperties);
        }
        if (child && FAILED(child->Initialize(size, data))) {
            drop();
        }
        return S_OK;
    }

    STDMETHODIMP IsInputFormatSupported(IAudioMediaType* opposite, IAudioMediaType* requested,
                                        IAudioMediaType** supported) override
    {
        if (supported) {
            *supported = nullptr;
        }
        if (child) {
            return child->IsInputFormatSupported(opposite, requested, supported);
        }
        return agree(opposite, requested, supported);
    }

    STDMETHODIMP IsOutputFormatSupported(IAudioMediaType* opposite, IAudioMediaType* requested,
                                         IAudioMediaType** supported) override
    {
        if (supported) {
            *supported = nullptr;
        }
        if (child) {
            return child->IsOutputFormatSupported(opposite, requested, supported);
        }
        return agree(opposite, requested, supported);
    }

    STDMETHODIMP GetInputChannelCount(UINT32* count) override
    {
        if (!count) {
            return E_POINTER;
        }
        if (child) {
            return child->GetInputChannelCount(count);
        }
        *count = channels;
        return S_OK;
    }

    STDMETHODIMP LockForProcess(UINT32 inCount, APO_CONNECTION_DESCRIPTOR** ins, UINT32 outCount,
                                APO_CONNECTION_DESCRIPTOR** outs) override
    {
        if (locked) {
            return APOERR_APO_LOCKED;
        }
        if (inCount != 1 || outCount != 1 || !ins || !outs || !ins[0] || !outs[0]) {
            return APOERR_NUM_CONNECTIONS_INVALID;
        }
        if (childConfig) {
            HRESULT hr = childConfig->LockForProcess(inCount, ins, outCount, outs);
            if (FAILED(hr)) {
                return hr;
            }
        }
        UNCOMPRESSEDAUDIOFORMAT f{};
        channels = 0;
        rate = 0;
        frameBytes = 0;
        uint32_t state = SKYEQ_EFFECT_FORMAT;
        if (ins[0]->pFormat && SUCCEEDED(ins[0]->pFormat->GetUncompressedAudioFormat(&f))) {
            channels = f.dwSamplesPerFrame;
            rate = static_cast<UINT32>(f.fFramesPerSecond + 0.5f);
            frameBytes = channels * f.dwBytesPerSampleContainer;
            if (f.guidFormatType == kFloat && f.dwBytesPerSampleContainer == 4 && channels == 2) {
                chunk = ins[0]->u32MaxFrameCount < SKYEQ_MAX_FRAMES ? ins[0]->u32MaxFrameCount : SKYEQ_MAX_FRAMES;
                skyeq_format format = {SKYEQ_ABI_VERSION, rate, 2, chunk};
                skyeq_status made = chunk == 0 ? SKYEQ_BAD_FORMAT : skyeq_create(&format, &eq);
                if (made == SKYEQ_OK) {
                    state = SKYEQ_EFFECT_READY;
                } else {
                    eq = nullptr;
                    state = made == SKYEQ_BAD_FORMAT ? SKYEQ_EFFECT_FORMAT : SKYEQ_EFFECT_FAILED;
                }
            }
        }
        listen();
        if (shared) {
            shared->channels = channels;
            shared->rate = rate;
            shared->state = state;
        }
        locked = true;
        return S_OK;
    }

    STDMETHODIMP UnlockForProcess() override
    {
        if (!locked) {
            return APOERR_ALREADY_UNLOCKED;
        }
        quiet();
        if (eq) {
            skyeq_destroy(eq);
            eq = nullptr;
        }
        if (childConfig) {
            childConfig->UnlockForProcess();
        }
        locked = false;
        return S_OK;
    }

    STDMETHODIMP_(void) APOProcess(UINT32 inCount, APO_CONNECTION_PROPERTY** ins, UINT32 outCount,
                                   APO_CONNECTION_PROPERTY** outs) override
    {
        if (inCount != 1 || outCount != 1 || !ins || !outs || !ins[0] || !outs[0]) {
            return;
        }
        APO_CONNECTION_PROPERTY* in = ins[0];
        APO_CONNECTION_PROPERTY* out = outs[0];
        UINT32 frames = in->u32ValidFrameCount;
        if (childRt) {
            childRt->APOProcess(inCount, ins, outCount, outs);
            frames = out->u32ValidFrameCount;
        } else {
            auto* src = reinterpret_cast<BYTE*>(in->pBuffer);
            auto* dst = reinterpret_cast<BYTE*>(out->pBuffer);
            if (in->u32BufferFlags == BUFFER_VALID && src != dst) {
                std::memcpy(dst, src, static_cast<size_t>(frames) * frameBytes);
            }
            out->u32ValidFrameCount = frames;
            out->u32BufferFlags = in->u32BufferFlags;
        }
        if (shared && out->u32BufferFlags == BUFFER_VALID) {
            InterlockedIncrement(reinterpret_cast<volatile LONG*>(&shared->heard));
        }
        if (!eq || !active.load(std::memory_order_acquire) || out->u32BufferFlags == BUFFER_INVALID) {
            return;
        }
        auto* samples = reinterpret_cast<float*>(out->pBuffer);
        if (out->u32BufferFlags == BUFFER_SILENT) {
            std::memset(samples, 0, static_cast<size_t>(frames) * frameBytes);
            out->u32BufferFlags = BUFFER_VALID;
        }
        for (UINT32 at = 0; at < frames; at += chunk) {
            UINT32 n = frames - at < chunk ? frames - at : chunk;
            skyeq_process(eq, samples + static_cast<size_t>(at) * 2, n);
        }
    }

    STDMETHODIMP_(UINT32) CalcInputFrames(UINT32 frames) override { return frames; }

    STDMETHODIMP_(UINT32) CalcOutputFrames(UINT32 frames) override { return frames; }

    STDMETHODIMP GetEffectsList(LPGUID* ids, UINT* count, HANDLE) override
    {
        if (!ids || !count) {
            return E_POINTER;
        }
        *ids = nullptr;
        *count = 0;
        return S_OK;
    }

private:
    HRESULT find(REFIID riid, void** ppv)
    {
        if (!ppv) {
            return E_POINTER;
        }
        IUnknown* found = nullptr;
        if (riid == __uuidof(IUnknown)) {
            *ppv = found = &self;
        } else if (riid == __uuidof(IAudioProcessingObject)) {
            *ppv = found = static_cast<IAudioProcessingObject*>(this);
        } else if (riid == __uuidof(IAudioProcessingObjectRT)) {
            *ppv = found = static_cast<IAudioProcessingObjectRT*>(this);
        } else if (riid == __uuidof(IAudioProcessingObjectConfiguration)) {
            *ppv = found = static_cast<IAudioProcessingObjectConfiguration*>(this);
        } else if (riid == __uuidof(IAudioSystemEffects)) {
            *ppv = found = static_cast<IAudioSystemEffects*>(this);
        } else if (riid == __uuidof(IAudioSystemEffects2)) {
            *ppv = found = static_cast<IAudioSystemEffects2*>(this);
        }
        if (!found) {
            *ppv = nullptr;
            return E_NOINTERFACE;
        }
        found->AddRef();
        return S_OK;
    }

    ~SkyEqApo()
    {
        if (locked) {
            UnlockForProcess();
        }
        drop();
        --gObjects;
    }

    void adopt(IPropertyStore* store)
    {
        if (!store) {
            return;
        }
        PROPVARIANT v;
        PropVariantInit(&v);
        CLSID id{};
        if (SUCCEEDED(store->GetValue(kChildKey, &v)) && v.vt == VT_LPWSTR && v.pwszVal
            && SUCCEEDED(CLSIDFromString(v.pwszVal, &id)) && id != kClsid
            && SUCCEEDED(CoCreateInstance(id, nullptr, CLSCTX_INPROC_SERVER, __uuidof(IAudioProcessingObject),
                                          reinterpret_cast<void**>(&child)))) {
            child->QueryInterface(__uuidof(IAudioProcessingObjectRT), reinterpret_cast<void**>(&childRt));
            child->QueryInterface(__uuidof(IAudioProcessingObjectConfiguration),
                                  reinterpret_cast<void**>(&childConfig));
            if (!childRt || !childConfig) {
                drop();
            }
        }
        PropVariantClear(&v);
    }

    void drop()
    {
        if (childConfig) {
            childConfig->Release();
            childConfig = nullptr;
        }
        if (childRt) {
            childRt->Release();
            childRt = nullptr;
        }
        if (child) {
            child->Release();
            child = nullptr;
        }
    }

    void listen()
    {
        SECURITY_ATTRIBUTES sa{sizeof(sa), nullptr, FALSE};
        PSECURITY_DESCRIPTOR sd = nullptr;
        if (ConvertStringSecurityDescriptorToSecurityDescriptorW(kAccess, SDDL_REVISION_1, &sd, nullptr)) {
            sa.lpSecurityDescriptor = sd;
        }
        mapping = CreateFileMappingW(INVALID_HANDLE_VALUE, &sa, PAGE_READWRITE, 0, sizeof(skyeq_shared),
                                     SKYEQ_SHARED_NAME);
        if (sd) {
            LocalFree(sd);
        }
        if (mapping) {
            shared = static_cast<skyeq_shared*>(
                MapViewOfFile(mapping, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, sizeof(skyeq_shared)));
        }
        stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
        if (shared && stop && eq) {
            control = std::thread([this] { follow(); });
        }
    }

    void quiet()
    {
        if (control.joinable()) {
            SetEvent(stop);
            control.join();
        }
        active.store(false, std::memory_order_release);
        if (stop) {
            CloseHandle(stop);
            stop = nullptr;
        }
        if (shared) {
            UnmapViewOfFile(shared);
            shared = nullptr;
        }
        if (mapping) {
            CloseHandle(mapping);
            mapping = nullptr;
        }
    }

    void follow()
    {
        uint32_t seen = 1;
        bool on = false;
        do {
            uint32_t first = shared->sequence;
            MemoryBarrier();
            bool enabled = shared->enabled != 0;
            if ((first & 1) || (first == seen && enabled == on)) {
                continue;
            }
            skyeq_params p;
            std::memcpy(&p, &shared->params, sizeof(p));
            MemoryBarrier();
            if (shared->sequence != first) {
                continue;
            }
            seen = first;
            on = enabled;
            bool taken = p.abi_version == SKYEQ_ABI_VERSION && skyeq_set_params(eq, &p) == SKYEQ_OK;
            if (enabled) {
                shared->state = taken ? SKYEQ_EFFECT_READY : SKYEQ_EFFECT_REFUSED;
            }
            active.store(enabled && taken, std::memory_order_release);
        } while (WaitForSingleObject(stop, 20) == WAIT_TIMEOUT);
    }

    IUnknown* outer;
    IAudioProcessingObject* child = nullptr;
    IAudioProcessingObjectRT* childRt = nullptr;
    IAudioProcessingObjectConfiguration* childConfig = nullptr;
    skyeq_instance* eq = nullptr;
    UINT32 channels = 0;
    UINT32 rate = 0;
    UINT32 frameBytes = 0;
    UINT32 chunk = 0;
    bool locked = false;
    std::atomic<bool> active{false};
    HANDLE mapping = nullptr;
    skyeq_shared* shared = nullptr;
    HANDLE stop = nullptr;
    std::thread control;
};

class Factory final : public IClassFactory {
public:
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) {
            return E_POINTER;
        }
        if (riid == __uuidof(IUnknown) || riid == __uuidof(IClassFactory)) {
            *ppv = static_cast<IClassFactory*>(this);
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }

    STDMETHODIMP_(ULONG) AddRef() override { return 2; }

    STDMETHODIMP_(ULONG) Release() override { return 1; }

    STDMETHODIMP CreateInstance(IUnknown* outer, REFIID riid, void** ppv) override
    {
        if (!ppv) {
            return E_POINTER;
        }
        *ppv = nullptr;
        if (outer && riid != __uuidof(IUnknown)) {
            return CLASS_E_NOAGGREGATION;
        }
        auto* apo = new (std::nothrow) SkyEqApo(outer);
        if (!apo) {
            return E_OUTOFMEMORY;
        }
        HRESULT hr = apo->self.QueryInterface(riid, ppv);
        apo->self.Release();
        return hr;
    }

    STDMETHODIMP LockServer(BOOL lock) override
    {
        gLocks += lock ? 1 : -1;
        return S_OK;
    }
};

Factory gFactory;

}

BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(module);
    }
    return TRUE;
}

STDAPI DllGetClassObject(REFCLSID clsid, REFIID riid, LPVOID* ppv)
{
    if (!ppv) {
        return E_POINTER;
    }
    *ppv = nullptr;
    if (clsid != kClsid) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    return gFactory.QueryInterface(riid, ppv);
}

STDAPI DllCanUnloadNow()
{
    return gObjects == 0 && gLocks == 0 ? S_OK : S_FALSE;
}
