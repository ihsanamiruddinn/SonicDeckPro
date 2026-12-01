SonicDeck Virtual Audio Driver (Windows WDM SysVAD)

SonicDeck Pro menggunakan arsitektur driver virtual mandiri berbasis Microsoft SysVAD (System Virtual Audio Device) agar aplikasi pihak ketiga (Discord, OBS Studio, Zoom, Steam, dan Game) dapat menangkap output audio SonicDeck Pro secara langsung melalui endpoint Microphone (SonicDeck Virtual Audio) tanpa memerlukan VB-Audio Virtual Cable.

1. Prasyarat Kompilasi Driver (Windows x64)

Visual Studio 2022 dengan workload Desktop development with C++.

Windows Software Development Kit (Windows SDK) versi 10.0.22621 atau terbaru.

Windows Driver Kit (WDK) versi yang sesuai dengan Windows SDK.

Kloning sampel resmi Microsoft Windows Driver Samples (audio/sysvad) sebagai kerangka dasar.

2. Langkah Kompilasi SonicDeckVirtualAudio.sys

Buka proyek SysVAD (sysvad.sln) di Visual Studio 2022.

Integrasikan kelas CSonicDeckVirtualWire dari sonicdeck_sysvad.cpp ke dalam minwavert.cpp (CMiniportWaveRTStream::WriteBytes pada pin Render dan CMiniportWaveRTStream::ReadBytes pada pin Capture).

Ganti file .inf bawaan dengan SonicDeckVirtualAudio.inf dari direktori ini.

Pilih konfigurasi Release | x64 dan jalankan Build Solution.

Salin hasil kompilasi SonicDeckVirtualAudio.sys dan SonicDeckVirtualAudio.cat ke folder SonicDeckPro/driver/.

3. Penandatanganan Test Certificate & Instalasi

Untuk pengujian lokal sebelum sertifikasi WHQL Microsoft:

# 1. Buat Self-Signed Code Signing Certificate (PowerShell Admin)
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=SonicDeck Audio Systems" -CertStoreLocation "Cert:\LocalMachine\My"
Export-Certificate -Cert $cert -FilePath .\SonicDeckTest.cer
Import-Certificate -FilePath .\SonicDeckTest.cer -CertStoreLocation "Cert:\LocalMachine\Root"
Import-Certificate -FilePath .\SonicDeckTest.cer -CertStoreLocation "Cert:\LocalMachine\TrustedPublisher"

# 2. Sign driver binary & catalog
signtool sign /v /fd SHA256 /s My /n "SonicDeck Audio Systems" .\SonicDeckVirtualAudio.sys
signtool sign /v /fd SHA256 /s My /n "SonicDeck Audio Systems" .\SonicDeckVirtualAudio.cat

# 3. Install driver secara otomatis
.\install_driver.ps1


4. Mode Fallback Otomatis

Selama SonicDeckVirtualAudio.sys belum di-build atau diinstal di sistem target, mesin audio Rust SonicDeck Pro (src-tauri/src/audio/engine.rs) secara otomatis mendeteksi ketiadaan endpoint tersebut dan beralih ke WASAPI Fallback Mode agar aplikasi tetap berjalan tanpa error dengan latensi rendah (~5.3ms).