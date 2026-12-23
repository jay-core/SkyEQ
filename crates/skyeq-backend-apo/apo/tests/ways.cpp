#include "../SkyEqApo.cpp"

#include <cstdio>

namespace {

std::vector<std::pair<int, std::wstring>> gWays;

void lay(HKEY fx)
{
    for (int n : {1, 2, 5, 6, 7, 13, 14, 15}) {
        RegDeleteValueW(fx, (L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}," + std::to_wstring(n)).c_str());
    }
    for (int n : {5, 6, 7}) {
        RegDeleteValueW(fx, (L"{d3993a3f-99c2-4402-b5ec-a92a0367664b}," + std::to_wstring(n)).c_str());
    }
    for (const auto& [n, id] : gWays) {
        std::wstring name = L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}," + std::to_wstring(n);
        std::wstring list = id;
        list.push_back(L'\0');
        std::wstring mode = kDefaultMode;
        mode.push_back(L'\0');
        bool ok = write(fx, name.c_str(), n > 7 ? text(list, REG_MULTI_SZ) : text(id));
        if (n > 4) {
            std::wstring where = L"{d3993a3f-99c2-4402-b5ec-a92a0367664b}," + std::to_wstring(n > 7 ? n - 8 : n);
            ok = write(fx, where.c_str(), text(mode, REG_MULTI_SZ)) && ok;
        }
        std::printf("  value %d %s\n", n, ok ? "written" : "refused");
    }
}

}

int wmain(int count, wchar_t** args)
{
    allow(L"SeBackupPrivilege");
    allow(L"SeRestorePrivilege");
    for (int i = 1; i + 1 < count; i += 2) {
        gWays.emplace_back(_wtoi(args[i]), args[i + 1]);
    }
    everyOutput(lay);
    return 0;
}
