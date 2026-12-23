#include <windows.h>
#include <objbase.h>
#include <olectl.h>
#include <mmdeviceapi.h>
#include <propidl.h>
#include <propsys.h>
#include <sddl.h>
#include <mmreg.h>
#include <audioenginebaseapo.h>

#include <atomic>
#include <cstring>
#include <new>
#include <optional>
#include <string>
#include <thread>
#include <vector>

#include "skyeq.h"

namespace {

const CLSID kClsid = {0x9e60e31f, 0xedd7, 0x4a10, {0x85, 0x9c, 0x3b, 0x87, 0x59, 0x0f, 0xa8, 0x92}};
const GUID kFloat = {0x00000003, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}};
const PROPERTYKEY kChildKey = {{0x8173394b, 0x2a84, 0x4b2e, {0xa9, 0x9c, 0x1e, 0xc4, 0x00, 0xfe, 0xa6, 0x30}}, 1};

const wchar_t kEfx[] = L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7";
const wchar_t kCompositeEfx[] = L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15";
const wchar_t kAssociation[] = L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},0";
const wchar_t kSysFx[] = L"{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5";
const wchar_t kChild[] = L"{8173394b-2a84-4b2e-a99c-1ec400fea630},1";
const wchar_t kMark[] = L"{8173394b-2a84-4b2e-a99c-1ec400fea630},2";
const wchar_t kBeforeComposite[] = L"{8173394b-2a84-4b2e-a99c-1ec400fea630},3";
const wchar_t kBeforeSysFx[] = L"{8173394b-2a84-4b2e-a99c-1ec400fea630},4";
const wchar_t kEfxModes[] = L"{d3993a3f-99c2-4402-b5ec-a92a0367664b},7";
const wchar_t kDefaultMode[] = L"{c18e2f7e-933d-4965-b7d1-1eef228d2af3}";
const wchar_t kRender[] = L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Render";
const wchar_t kAudio[] = L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Audio";
const wchar_t kBackup[] = L"SOFTWARE\\SkyEQ\\Apo";
const wchar_t kProtected[] = L"DisableProtectedAudioDG";
const wchar_t kAccess[] = L"D:(A;;GA;;;SY)(A;;GA;;;LS)(A;;GA;;;WR)(A;;GA;;;BA)(A;;GRGW;;;IU)(A;;GRGW;;;AU)";
const DWORD kAbsent = 0xffffffff;

HMODULE gModule = nullptr;

void trace(const char* what, long code = 0)
{
#ifdef SKYEQ_TRACE
    HANDLE f = CreateFileW(L"C:\\Users\\Public\\skyeq-apo.log", FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_ALWAYS, 0, nullptr);
    if (f != INVALID_HANDLE_VALUE) {
        char line[256];
        int n = wsprintfA(line, "%lu %s 0x%08lx\r\n", GetCurrentProcessId(), what, code);
        DWORD done = 0;
        WriteFile(f, line, static_cast<DWORD>(n), &done, nullptr);
        CloseHandle(f);
    }
#else
    (void)what;
    (void)code;
#endif
}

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
        trace("registration read");
        return S_OK;
    }

    STDMETHODIMP Initialize(UINT32 size, BYTE* data) override
    {
        trace("initialize, bytes", static_cast<long>(size));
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
        trace("input format asked");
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
        trace("output format asked");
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
        if (ins[0]->pFormat && SUCCEEDED(ins[0]->pFormat->GetUncompressedAudioFormat(&f))) {
            channels = f.dwSamplesPerFrame;
            rate = static_cast<UINT32>(f.fFramesPerSecond + 0.5f);
            frameBytes = channels * f.dwBytesPerSampleContainer;
            if (f.guidFormatType == kFloat && f.dwBytesPerSampleContainer == 4 && channels == 2) {
                chunk = ins[0]->u32MaxFrameCount < SKYEQ_MAX_FRAMES ? ins[0]->u32MaxFrameCount : SKYEQ_MAX_FRAMES;
                skyeq_format format = {SKYEQ_ABI_VERSION, rate, 2, chunk};
                if (chunk == 0 || skyeq_create(&format, &eq) != SKYEQ_OK) {
                    eq = nullptr;
                }
            }
        }
        trace("lock, channels", static_cast<long>(channels));
        listen();
        if (shared) {
            shared->channels = channels;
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
            trace("asked for an unknown interface", static_cast<long>(riid.Data1));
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
        trace("shared block", mapping ? 0 : static_cast<long>(GetLastError()));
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
            bool ok = enabled && p.abi_version == SKYEQ_ABI_VERSION && skyeq_set_params(eq, &p) == SKYEQ_OK;
            active.store(ok, std::memory_order_release);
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
        trace(outer ? "create inside another object" : "create alone");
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

struct Value {
    DWORD type = REG_NONE;
    std::vector<BYTE> data;
};

std::optional<Value> read(HKEY key, const wchar_t* name)
{
    Value v;
    DWORD size = 0;
    if (RegQueryValueExW(key, name, nullptr, &v.type, nullptr, &size) != ERROR_SUCCESS) {
        return std::nullopt;
    }
    v.data.resize(size);
    if (RegQueryValueExW(key, name, nullptr, &v.type, v.data.data(), &size) != ERROR_SUCCESS) {
        return std::nullopt;
    }
    v.data.resize(size);
    return v;
}

bool write(HKEY key, const wchar_t* name, const Value& v)
{
    return RegSetValueExW(key, name, 0, v.type, v.data.data(), static_cast<DWORD>(v.data.size())) == ERROR_SUCCESS;
}

Value text(const std::wstring& s, DWORD type = REG_SZ)
{
    Value v{type, {}};
    auto* bytes = reinterpret_cast<const BYTE*>(s.c_str());
    v.data.assign(bytes, bytes + (s.size() + 1) * sizeof(wchar_t));
    return v;
}

Value number(DWORD n)
{
    Value v{REG_DWORD, std::vector<BYTE>(sizeof(DWORD))};
    std::memcpy(v.data.data(), &n, sizeof(n));
    return v;
}

DWORD numberOf(const Value& v)
{
    DWORD n = 0;
    if (v.type == REG_DWORD && v.data.size() >= sizeof(n)) {
        std::memcpy(&n, v.data.data(), sizeof(n));
    }
    return n;
}

std::wstring stringOf(const Value& v)
{
    std::wstring s(reinterpret_cast<const wchar_t*>(v.data.data()), v.data.size() / sizeof(wchar_t));
    while (!s.empty() && s.back() == L'\0') {
        s.pop_back();
    }
    return s;
}

HKEY open(const std::wstring& path)
{
    HKEY key = nullptr;
    if (RegCreateKeyExW(HKEY_LOCAL_MACHINE, path.c_str(), 0, nullptr, REG_OPTION_BACKUP_RESTORE, KEY_ALL_ACCESS,
                        nullptr, &key, nullptr)
        != ERROR_SUCCESS) {
        return nullptr;
    }
    return key;
}

void allow(const wchar_t* privilege)
{
    HANDLE token = nullptr;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &token)) {
        return;
    }
    TOKEN_PRIVILEGES tp{};
    tp.PrivilegeCount = 1;
    tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
    if (LookupPrivilegeValueW(nullptr, privilege, &tp.Privileges[0].Luid)) {
        AdjustTokenPrivileges(token, FALSE, &tp, 0, nullptr, nullptr);
    }
    CloseHandle(token);
}

std::wstring clsidText()
{
    wchar_t id[40] = {};
    StringFromGUID2(kClsid, id, 40);
    return id;
}

bool isOurs(const Value& v)
{
    CLSID id{};
    return SUCCEEDED(CLSIDFromString(stringOf(v).c_str(), &id)) && id == kClsid;
}

bool declareModes(HKEY fx)
{
    if (read(fx, kEfxModes)) {
        return false;
    }
    std::wstring modes = kDefaultMode;
    modes.push_back(L'\0');
    return write(fx, kEfxModes, text(modes, REG_MULTI_SZ));
}

void attach(HKEY fx)
{
    if (auto before = read(fx, kMark)) {
        if (declareModes(fx)) {
            write(fx, kMark, number(numberOf(*before) | 4));
        }
        return;
    }
    DWORD mark = 1;
    std::wstring ours = clsidText();
    auto composite = read(fx, kCompositeEfx);
    if (composite && composite->type == REG_MULTI_SZ) {
        write(fx, kBeforeComposite, *composite);
        std::wstring list = stringOf(*composite);
        if (!list.empty()) {
            list.push_back(L'\0');
        }
        list += ours;
        list.push_back(L'\0');
        write(fx, kCompositeEfx, text(list, REG_MULTI_SZ));
    } else {
        auto efx = read(fx, kEfx);
        if (efx && efx->type == REG_SZ && !isOurs(*efx)) {
            write(fx, kChild, *efx);
        }
        write(fx, kEfx, text(ours));
    }
    if (!read(fx, kAssociation)) {
        write(fx, kAssociation, text(L"{00000000-0000-0000-0000-000000000000}"));
        mark |= 2;
    }
    if (declareModes(fx)) {
        mark |= 4;
    }
    if (auto sysfx = read(fx, kSysFx)) {
        write(fx, kBeforeSysFx, *sysfx);
    }
    write(fx, kSysFx, number(0));
    write(fx, kMark, number(mark));
}

void detach(HKEY fx)
{
    auto mark = read(fx, kMark);
    if (!mark) {
        return;
    }
    if (auto composite = read(fx, kBeforeComposite)) {
        write(fx, kCompositeEfx, *composite);
        RegDeleteValueW(fx, kBeforeComposite);
    } else if (auto child = read(fx, kChild)) {
        write(fx, kEfx, *child);
        RegDeleteValueW(fx, kChild);
    } else {
        RegDeleteValueW(fx, kEfx);
    }
    if (numberOf(*mark) & 2) {
        RegDeleteValueW(fx, kAssociation);
    }
    if (auto sysfx = read(fx, kBeforeSysFx)) {
        write(fx, kSysFx, *sysfx);
        RegDeleteValueW(fx, kBeforeSysFx);
    } else {
        RegDeleteValueW(fx, kSysFx);
    }
    if (numberOf(*mark) & 4) {
        RegDeleteValueW(fx, kEfxModes);
    }
    RegDeleteValueW(fx, kMark);
}

void everyOutput(void (*change)(HKEY))
{
    HKEY render = nullptr;
    if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, kRender, 0, KEY_READ, &render) != ERROR_SUCCESS) {
        return;
    }
    std::vector<std::wstring> names;
    wchar_t name[256];
    for (DWORD i = 0;; ++i) {
        DWORD length = 256;
        if (RegEnumKeyExW(render, i, name, &length, nullptr, nullptr, nullptr, nullptr) != ERROR_SUCCESS) {
            break;
        }
        names.emplace_back(name, length);
    }
    RegCloseKey(render);
    for (const auto& n : names) {
        if (HKEY fx = open(std::wstring(kRender) + L"\\" + n + L"\\FxProperties")) {
            change(fx);
            RegCloseKey(fx);
        }
    }
}

bool registerClass(const std::wstring& path)
{
    std::wstring id = clsidText();
    bool ok = true;
    HKEY key = open(L"SOFTWARE\\Classes\\CLSID\\" + id);
    ok = key && write(key, nullptr, text(L"SkyEQ")) && ok;
    if (key) {
        RegCloseKey(key);
    }
    key = open(L"SOFTWARE\\Classes\\CLSID\\" + id + L"\\InprocServer32");
    ok = key && write(key, nullptr, text(path)) && write(key, L"ThreadingModel", text(L"Both")) && ok;
    if (key) {
        RegCloseKey(key);
    }
    key = open(L"SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\" + id);
    if (!key) {
        return false;
    }
    wchar_t apoInterface[40] = {};
    StringFromGUID2(__uuidof(IAudioProcessingObject), apoInterface, 40);
    ok = write(key, L"FriendlyName", text(L"SkyEQ")) && write(key, L"Copyright", text(L"SkyEQ contributors"))
        && write(key, L"MajorVersion", number(1)) && write(key, L"MinorVersion", number(2))
        && write(key, L"Flags", number(APO_FLAG_DEFAULT)) && write(key, L"MinInputConnections", number(1))
        && write(key, L"MaxInputConnections", number(1)) && write(key, L"MinOutputConnections", number(1))
        && write(key, L"MaxOutputConnections", number(1)) && write(key, L"MaxInstances", number(0xffffffff))
        && write(key, L"NumAPOInterfaces", number(1)) && write(key, L"APOInterface0", text(apoInterface)) && ok;
    RegCloseKey(key);
    return ok;
}

bool unprotect()
{
    HKEY audio = open(kAudio);
    HKEY backup = open(kBackup);
    bool ok = audio && backup;
    if (ok && !read(backup, kProtected)) {
        auto before = read(audio, kProtected);
        write(backup, kProtected, number(before ? numberOf(*before) : kAbsent));
    }
    ok = ok && write(audio, kProtected, number(1));
    if (audio) {
        RegCloseKey(audio);
    }
    if (backup) {
        RegCloseKey(backup);
    }
    return ok;
}

void reprotect()
{
    HKEY backup = open(kBackup);
    HKEY audio = open(kAudio);
    if (backup && audio) {
        if (auto before = read(backup, kProtected)) {
            if (numberOf(*before) == kAbsent) {
                RegDeleteValueW(audio, kProtected);
            } else {
                write(audio, kProtected, *before);
            }
        }
    }
    if (audio) {
        RegCloseKey(audio);
    }
    if (backup) {
        RegCloseKey(backup);
    }
    RegDeleteTreeW(HKEY_LOCAL_MACHINE, kBackup);
    RegDeleteKeyW(HKEY_LOCAL_MACHINE, L"SOFTWARE\\SkyEQ");
}

}

BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH) {
        gModule = module;
        DisableThreadLibraryCalls(module);
        trace("loaded");
    }
    return TRUE;
}

STDAPI DllGetClassObject(REFCLSID clsid, REFIID riid, LPVOID* ppv)
{
    if (!ppv) {
        return E_POINTER;
    }
    *ppv = nullptr;
    trace("class asked for");
    if (clsid != kClsid) {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    return gFactory.QueryInterface(riid, ppv);
}

STDAPI DllCanUnloadNow()
{
    return gObjects == 0 && gLocks == 0 ? S_OK : S_FALSE;
}

STDAPI DllRegisterServer()
{
    wchar_t path[MAX_PATH];
    DWORD length = GetModuleFileNameW(gModule, path, MAX_PATH);
    if (length == 0 || length == MAX_PATH) {
        return SELFREG_E_CLASS;
    }
    allow(L"SeBackupPrivilege");
    allow(L"SeRestorePrivilege");
    if (!registerClass(std::wstring(path, length)) || !unprotect()) {
        return SELFREG_E_CLASS;
    }
    everyOutput(attach);
    return S_OK;
}

STDAPI DllUnregisterServer()
{
    allow(L"SeBackupPrivilege");
    allow(L"SeRestorePrivilege");
    everyOutput(detach);
    std::wstring id = clsidText();
    RegDeleteTreeW(HKEY_LOCAL_MACHINE, (L"SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\" + id).c_str());
    RegDeleteKeyW(HKEY_LOCAL_MACHINE, (L"SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\" + id).c_str());
    RegDeleteTreeW(HKEY_LOCAL_MACHINE, (L"SOFTWARE\\Classes\\CLSID\\" + id).c_str());
    RegDeleteKeyW(HKEY_LOCAL_MACHINE, (L"SOFTWARE\\Classes\\CLSID\\" + id).c_str());
    reprotect();
    return S_OK;
}
