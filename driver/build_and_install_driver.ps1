$ErrorActionPreference = "Stop"

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host "[ERROR] Jalankan PowerShell sebagai Administrator terlebih dahulu!" -ForegroundColor Red
    exit 1
}

$DriverDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$WorkDir   = Join-Path $env:TEMP "SonicDeck_SignedX64Driver"
if (Test-Path $WorkDir) { Remove-Item $WorkDir -Recurse -Force -ErrorAction SilentlyContinue }
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

Write-Host "=== SonicDeck Pro - Signed x64 Virtual Audio Driver Installer (~50 KB) ===" -ForegroundColor Cyan

Remove-Item (Join-Path $DriverDir "VirtualAudioDriver.*") -Force -ErrorAction SilentlyContinue
Remove-Item (Join-Path $DriverDir "virtualaudiodriver.*") -Force -ErrorAction SilentlyContinue
Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object {
    $_.InstanceId -like "ROOT\VIRTUALAUDIODRIVER*" -or $_.InstanceId -like "ROOT\UNITRAMIC*"
} | ForEach-Object {
    pnputil /remove-device $_.InstanceId | Out-Null
}

Write-Host "[1/4] Mengunduh paket driver x64 WDM Virtual Audio (~50 KB)..." -ForegroundColor Cyan
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$zipPath = Join-Path $WorkDir "SignedVirtualAudio_x64.zip"
$apiUrl  = "https://api.github.com/repos/unitra-ai/Unitra.Mic.Driver/releases/latest"
$release = Invoke-RestMethod -Uri $apiUrl -Headers @{ "User-Agent" = "SonicDeckPro-Installer" } -TimeoutSec 25
$asset   = $release.assets | Where-Object { $_.name -match "x64.*\.zip$" } | Select-Object -First 1

if (-not $asset) {
    Write-Host "[ERROR] Paket rilis x64 tidak ditemukan di repositori." -ForegroundColor Red
    exit 1
}

Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zipPath -UseBasicParsing -TimeoutSec 30
Expand-Archive -Path $zipPath -DestinationPath $WorkDir -Force

$infFile = Get-ChildItem -Path $WorkDir -Filter "*.inf" -Recurse | Select-Object -First 1
if (-not $infFile) {
    Write-Host "[ERROR] File .inf tidak ditemukan di dalam arsip driver x64." -ForegroundColor Red
    exit 1
}

Copy-Item -Path (Join-Path $infFile.DirectoryName "*") -Destination $DriverDir -Force
$InstalledInf = Join-Path $DriverDir $infFile.Name

$infText = Get-Content $InstalledInf -Raw
$hardwareId = "Root\UnitraMic"
if ($infText -match '(?m)^[^;\r\n].*=\s*[^,\r\n]+,\s*(Root\\[^\s\r\n]+)') {
    $hardwareId = $Matches[1].Trim()
}

Write-Host "[OK] Driver x64 siap: $($infFile.Name) (Hardware ID: $hardwareId)" -ForegroundColor Green

Write-Host "[2/4] Memasang perangkat virtual audio x64 ke kernel Windows..." -ForegroundColor Cyan
$csharpCode = @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public class SonicDeckNativeDriver {
    [StructLayout(LayoutKind.Sequential)]
    public struct SP_DEVINFO_DATA {
        public uint cbSize;
        public Guid ClassGuid;
        public uint DevInst;
        public IntPtr Reserved;
    }

    [StructLayout(LayoutKind.Sequential, Pack = 1)]
    public struct TokPriv1Luid {
        public int Count;
        public long Luid;
        public int Attr;
    }

    [DllImport("advapi32.dll", ExactSpelling = true, SetLastError = true)]
    static extern bool OpenProcessToken(IntPtr h, int acc, ref IntPtr phtok);

    [DllImport("advapi32.dll", SetLastError = true)]
    static extern bool LookupPrivilegeValue(string host, string name, ref long pluid);

    [DllImport("advapi32.dll", ExactSpelling = true, SetLastError = true)]
    static extern bool AdjustTokenPrivileges(IntPtr htok, bool disall, ref TokPriv1Luid newst, int len, IntPtr prev, IntPtr relen);

    [DllImport("kernel32.dll", ExactSpelling = true)]
    static extern IntPtr GetCurrentProcess();

    public static void EnablePrivilege(string privName) {
        IntPtr htok = IntPtr.Zero;
        if (!OpenProcessToken(GetCurrentProcess(), 0x28, ref htok)) return;
        TokPriv1Luid tp = new TokPriv1Luid { Count = 1, Luid = 0, Attr = 0x2 };
        LookupPrivilegeValue(null, privName, ref tp.Luid);
        AdjustTokenPrivileges(htok, false, ref tp, 0, IntPtr.Zero, IntPtr.Zero);
    }

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool SetupDiGetINFClassW(string InfName, out Guid ClassGuid, StringBuilder ClassName, uint ClassNameSize, out uint RequiredSize);

    [DllImport("setupapi.dll", SetLastError = true)]
    static extern IntPtr SetupDiCreateDeviceInfoList(ref Guid ClassGuid, IntPtr hwndParent);

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool SetupDiCreateDeviceInfoW(IntPtr DeviceInfoSet, string DeviceName, ref Guid ClassGuid, string DeviceDescription, IntPtr hwndParent, uint CreationFlags, ref SP_DEVINFO_DATA DeviceInfoData);

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool SetupDiSetDeviceRegistryPropertyW(IntPtr DeviceInfoSet, ref SP_DEVINFO_DATA DeviceInfoData, uint Property, byte[] PropertyBuffer, uint PropertyBufferSize);

    [DllImport("setupapi.dll", SetLastError = true)]
    static extern bool SetupDiCallClassInstaller(uint InstallFunction, IntPtr DeviceInfoSet, ref SP_DEVINFO_DATA DeviceInfoData);

    [DllImport("setupapi.dll", SetLastError = true)]
    static extern bool SetupDiDestroyDeviceInfoList(IntPtr DeviceInfoSet);

    [DllImport("newdev.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool DiInstallDriverW(IntPtr hwndParent, string FullInfPath, uint Flags, out bool NeedReboot);

    public static void Install(string infPath, string hardwareId) {
        Guid classGuid;
        StringBuilder className = new StringBuilder(256);
        uint reqSize;
        if (!SetupDiGetINFClassW(infPath, out classGuid, className, 256, out reqSize)) {
            throw new Exception("SetupDiGetINFClassW gagal: " + Marshal.GetLastWin32Error());
        }

        IntPtr hDevInfo = SetupDiCreateDeviceInfoList(ref classGuid, IntPtr.Zero);
        if (hDevInfo == new IntPtr(-1)) {
            throw new Exception("SetupDiCreateDeviceInfoList gagal: " + Marshal.GetLastWin32Error());
        }

        try {
            SP_DEVINFO_DATA devData = new SP_DEVINFO_DATA();
            devData.cbSize = (uint)Marshal.SizeOf(typeof(SP_DEVINFO_DATA));

            if (!SetupDiCreateDeviceInfoW(hDevInfo, className.ToString(), ref classGuid, null, IntPtr.Zero, 1, ref devData)) {
                throw new Exception("SetupDiCreateDeviceInfoW gagal: " + Marshal.GetLastWin32Error());
            }

            byte[] hwBytes = Encoding.Unicode.GetBytes(hardwareId + "\0\0");
            if (!SetupDiSetDeviceRegistryPropertyW(hDevInfo, ref devData, 1, hwBytes, (uint)hwBytes.Length)) {
                throw new Exception("SetupDiSetDeviceRegistryPropertyW gagal: " + Marshal.GetLastWin32Error());
            }

            if (!SetupDiCallClassInstaller(0x19, hDevInfo, ref devData)) {
                throw new Exception("SetupDiCallClassInstaller gagal: " + Marshal.GetLastWin32Error());
            }
        } finally {
            SetupDiDestroyDeviceInfoList(hDevInfo);
        }

        bool needReboot;
        if (!DiInstallDriverW(IntPtr.Zero, infPath, 0, out needReboot)) {
            throw new Exception("DiInstallDriverW gagal: " + Marshal.GetLastWin32Error());
        }
    }
}
"@

Add-Type -TypeDefinition $csharpCode -Language CSharp
[SonicDeckNativeDriver]::Install($InstalledInf, $hardwareId)

Write-Host "[3/4] Menyesuaikan nama perangkat menjadi 'Microphone (SonicDeck Virtual Audio)'..." -ForegroundColor Cyan
Start-Sleep -Seconds 2
[SonicDeckNativeDriver]::EnablePrivilege("SeTakeOwnershipPrivilege")
[SonicDeckNativeDriver]::EnablePrivilege("SeRestorePrivilege")

$adminSid = New-Object System.Security.Principal.SecurityIdentifier([System.Security.Principal.WellKnownSidType]::BuiltinAdministratorsSid, $null)
$rule = New-Object System.Security.AccessControl.RegistryAccessRule(
    $adminSid,
    [System.Security.AccessControl.RegistryRights]::FullControl,
    [System.Security.AccessControl.InheritanceFlags]::ContainerInherit,
    [System.Security.AccessControl.PropagationFlags]::None,
    [System.Security.AccessControl.AccessControlType]::Allow
)

$renamedCount = 0
foreach ($flow in @("Capture", "Render")) {
    $baseSubKey = "SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\$flow"
    $baseKey = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($baseSubKey, $false)
    if ($null -eq $baseKey) { continue }

    foreach ($guid in $baseKey.GetSubKeyNames()) {
        $propSubKey = "$baseSubKey\$guid\Properties"
        $readProp = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($propSubKey, $false)
        if ($null -eq $readProp) { continue }

        $friendly14 = $readProp.GetValue("{a45c254e-df1c-4efd-8020-67d146a850e0},14")
        $friendly6  = $readProp.GetValue("{b3f8fa53-0004-438e-9003-51a46e139bfc},6")
        $readProp.Close()

        $combined = "$friendly14 $friendly6"
        if ($combined -match "Unitra|Virtual Audio|Virtual Mic|SonicDeck") {
            try {
                $aclKey = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey(
                    $propSubKey,
                    [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree,
                    [System.Security.AccessControl.RegistryRights]::TakeOwnership -bor [System.Security.AccessControl.RegistryRights]::ChangePermissions
                )
                $acl = $aclKey.GetAccessControl()
                $acl.SetOwner($adminSid)
                $aclKey.SetAccessControl($acl)
                $acl.SetAccessRule($rule)
                $aclKey.SetAccessControl($acl)
                $aclKey.Close()

                $writeProp = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey($propSubKey, $true)
                $writeProp.SetValue("{a45c254e-df1c-4efd-8020-67d146a850e0},14", "SonicDeck Virtual Audio", [Microsoft.Win32.RegistryValueKind]::String)
                $writeProp.SetValue("{b3f8fa53-0004-438e-9003-51a46e139bfc},6", "SonicDeck Virtual Audio", [Microsoft.Win32.RegistryValueKind]::String)
                $writeProp.Close()
                $renamedCount++
            } catch {
                Write-Host "[WARN] Gagal mengubah properti pada ${guid}: $_" -ForegroundColor Yellow
            }
        }
    }
    $baseKey.Close()
}

Write-Host "[4/4] Memuat ulang layanan Windows Audio (Audiosrv)..." -ForegroundColor Cyan
Restart-Service -Name "Audiosrv" -Force -ErrorAction SilentlyContinue
Remove-Item $WorkDir -Recurse -Force -ErrorAction SilentlyContinue

Write-Host ""
Write-Host "[BERHASIL] Driver Virtual Audio x64 terpasang (Ukuran: ~50 KB, Endpoint diperbarui: $renamedCount)!" -ForegroundColor Green
