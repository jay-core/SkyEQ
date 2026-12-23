#include <windows.h>
#include <endpointvolume.h>
#include <mmdeviceapi.h>
#include <mmreg.h>
#include <propidl.h>
#include <propsys.h>
#include <wrl/client.h>

#include <cstdint>
#include <cstring>
#include <cwchar>

using Microsoft::WRL::ComPtr;

namespace {

const PROPERTYKEY kLabel = {{0xa45c254e, 0xdf1c, 0x4efd, {0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0}}, 2};
const PROPERTYKEY kBus = {{0xa45c254e, 0xdf1c, 0x4efd, {0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0}}, 24};
const PROPERTYKEY kDevice = {{0xb3f8fa53, 0x0004, 0x438e, {0x90, 0x03, 0x51, 0xa4, 0x6e, 0x13, 0x9b, 0xfc}}, 6};
const PROPERTYKEY kForm = {{0x1da5d803, 0xd492, 0x4edd, {0x8c, 0x23, 0xe0, 0xc0, 0xff, 0xee, 0x7f, 0x0e}}, 0};
const PROPERTYKEY kFormat = {{0xf19f064d, 0x082c, 0x4e27, {0xbc, 0x73, 0x68, 0x82, 0xa1, 0xbb, 0x8e, 0x4c}}, 0};

struct Com {
    Com() : hr(CoInitializeEx(nullptr, COINIT_MULTITHREADED)) {}
    ~Com()
    {
        if (SUCCEEDED(hr)) {
            CoUninitialize();
        }
    }
    HRESULT hr;
};

struct Property {
    Property(IPropertyStore* store, const PROPERTYKEY& key)
    {
        PropVariantInit(&v);
        store->GetValue(key, &v);
    }
    ~Property() { PropVariantClear(&v); }
    PROPVARIANT v;
};

template <size_t N>
void copy(wchar_t (&to)[N], const wchar_t* from)
{
    if (from) {
        wcsncpy_s(to, N, from, _TRUNCATE);
    }
}

template <size_t N>
void text(IPropertyStore* store, const PROPERTYKEY& key, wchar_t (&to)[N])
{
    Property p(store, key);
    copy(to, p.v.vt == VT_LPWSTR ? p.v.pwszVal : nullptr);
}

HRESULT devices(ComPtr<IMMDeviceEnumerator>& all)
{
    return CoCreateInstance(__uuidof(MMDeviceEnumerator), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&all));
}

}

extern "C" {

struct skyeq_output {
    wchar_t id[256];
    wchar_t label[256];
    wchar_t device[256];
    wchar_t bus[64];
    uint32_t form;
    uint32_t rate;
    uint32_t channels;
    uint32_t is_default;
};

int32_t skyeq_outputs(skyeq_output* out, uint32_t room, uint32_t* count)
{
    *count = 0;
    Com com;
    ComPtr<IMMDeviceEnumerator> all;
    HRESULT hr = devices(all);
    if (FAILED(hr)) {
        return hr;
    }
    ComPtr<IMMDeviceCollection> list;
    hr = all->EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE, &list);
    if (FAILED(hr)) {
        return hr;
    }
    wchar_t standard[256] = {};
    ComPtr<IMMDevice> device;
    if (SUCCEEDED(all->GetDefaultAudioEndpoint(eRender, eConsole, &device))) {
        LPWSTR id = nullptr;
        if (SUCCEEDED(device->GetId(&id))) {
            copy(standard, id);
            CoTaskMemFree(id);
        }
    }
    UINT n = 0;
    list->GetCount(&n);
    for (UINT i = 0; i < n && *count < room; ++i) {
        ComPtr<IPropertyStore> store;
        LPWSTR id = nullptr;
        if (FAILED(list->Item(i, device.ReleaseAndGetAddressOf()))
            || FAILED(device->OpenPropertyStore(STGM_READ, &store)) || FAILED(device->GetId(&id))) {
            continue;
        }
        skyeq_output& o = out[*count];
        std::memset(&o, 0, sizeof(o));
        copy(o.id, id);
        CoTaskMemFree(id);
        text(store.Get(), kLabel, o.label);
        text(store.Get(), kDevice, o.device);
        text(store.Get(), kBus, o.bus);
        Property form(store.Get(), kForm);
        o.form = form.v.vt == VT_UI4 ? form.v.ulVal : 0xffffffff;
        Property format(store.Get(), kFormat);
        if (format.v.vt == VT_BLOB && format.v.blob.cbSize >= sizeof(PCMWAVEFORMAT)) {
            PCMWAVEFORMAT f;
            std::memcpy(&f, format.v.blob.pBlobData, sizeof(f));
            o.rate = f.wf.nSamplesPerSec;
            o.channels = f.wf.nChannels;
        }
        o.is_default = wcscmp(o.id, standard) == 0 ? 1 : 0;
        ++*count;
    }
    return S_OK;
}

float skyeq_output_peak(const wchar_t* id)
{
    Com com;
    ComPtr<IMMDeviceEnumerator> all;
    ComPtr<IMMDevice> device;
    ComPtr<IAudioMeterInformation> meter;
    float peak = 0.0f;
    if (FAILED(devices(all)) || FAILED(all->GetDevice(id, &device))
        || FAILED(device->Activate(__uuidof(IAudioMeterInformation), CLSCTX_ALL, nullptr,
                                   reinterpret_cast<void**>(meter.GetAddressOf())))
        || FAILED(meter->GetPeakValue(&peak))) {
        return 0.0f;
    }
    return peak;
}

}
