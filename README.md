<div align="center">

# SonicDeck Pro

**Pengubah suara real-time latensi rendah, mixer audio dual-bus WASAPI, penangkap audio aplikasi terisolasi, dan soundboard polifonik 16-slot untuk Windows.**

<br />

<p align="center">
  <a href="https://github.com/ihsanamiruddinn/SonicDeckPro/releases/latest/download/SonicDeckPro-win-x64.zip">
    <img src="docs/download-button.svg" alt="Unduh SonicDeck Pro untuk Windows" width="280">
  </a>
</p>

<p align="center">
  Versi 1.0.0 · Windows 10 / 11 (64-bit) ·
  <a href="https://github.com/ihsanamiruddinn/SonicDeckPro/releases">Riwayat rilis</a>
</p>
<p align="center">
  <a href="https://saweria.co/ihsanamiruddin" target="_blank">
    <img src="https://img.shields.io/badge/SAWERIA-faae2b?style=for-the-badge&logo=GitHub-Sponsors&logoColor=white" alt="Traktir Developer via Saweria">
  </a>
</p>

<br />

<p align="center">
  <img src="assets/screenshots/Capture.PNG?v=2" alt="Tampilan Konsol Studio SonicDeck Pro" width="860">
</p>

</div>

---

## Fitur

| | |
|---|---|
| **Real-Time Voice Changer DSP** | Menggunakan **WSOLA Pitch Shifter** dan **Cepstral Formant Sculptor** untuk mengubah nada (*pitch*) serta karakter vokal secara alami dengan 7 preset siap pakai (*Studio Clean, Female Voice, Deep Bass, Chipmunk, Walkie-Talkie, Cave Echo, Cyber Robot*). |
| **Dual-Bus WASAPI Audio Router** | Memisahkan jalur siaran ke **Virtual Bus 1** (terdengar di Discord, Roblox, OBS, Zoom, atau game) dan jalur **Monitor Output** (headphone Anda) dengan tombol **Hear Myself** serta **Hear Soundboard** independen. |
| **Penangkap Audio Aplikasi** | Menangkap audio dari satu aplikasi tertentu saja (misalnya Chrome, Spotify, atau game) melalui *WASAPI Process Loopback* dan menyalurkannya ke mikrofon virtual tanpa mencampur suara aplikasi lain. |
| **Polyphonic Soundboard 16-Slot** | Memutar hingga 16 efek suara secara bersamaan (**Overlap / Poly**) atau saling memotong (**Single / Cut**), dilengkapi *Drag & Drop* file lokal (`MP3, WAV, OGG, FLAC, M4A, MP4, WebM`), kontrol volume per-pad (`0%–250%`), *Loop*, dan *Trim Start/End*. |
| **Integrasi MyInstants Indonesia** | Mencari, mendengarkan *preview*, mengunduh, dan memasang efek suara viral dari *MyInstants Indonesia* langsung ke slot pad dalam satu klik. |
| **Global Hotkey & System Tray** | Pintasan keyboard global yang tetap aktif saat bermain game *fullscreen*, serta opsi **Masuk ke System Tray** saat jendela ditutup agar efek suara dan hotkey tetap berjalan di latar belakang. |
| **Driver Virtual Audio WDM Mandiri** | Dilengkapi skrip instalasi PowerShell otomatis untuk memasang endpoint **`Microphone (SonicDeck Virtual Audio)`** tanpa perlu *VB-Audio Virtual Cable*, serta mode *WASAPI Fallback* otomatis. |

## Persyaratan

- Windows 10 (versi 2004 / Build 19041 ke atas) atau Windows 11, 64-bit
- Hak akses **Administrator** (hanya diperlukan satu kali saat memasang driver mikrofon virtual)
- Microsoft Edge WebView2 Runtime (sudah terpasang secara bawaan pada Windows 10 dan Windows 11)

## Instalasi

1. Klik tombol **Unduh untuk Windows** di atas (file `SonicDeckPro-win-x64.zip`).
2. Ekstrak file zip ke folder permanen, misalnya `D:\Apps\SonicDeckPro`. Jangan dijalankan langsung dari dalam arsip zip.
3. *(Opsional / Direkomendasikan)* Untuk memunculkan perangkat **`Microphone (SonicDeck Virtual Audio)`** di Discord, Roblox, atau OBS Studio, buka **PowerShell sebagai Administrator** di dalam folder `driver\`, lalu jalankan:
   ```powershell
   .\build_and_install_driver.ps1
   ```
4. Jalankan `SonicDeck Pro.exe`.

> **Muncul peringatan "Windows protected your PC"?**
> Aplikasi ini belum memiliki tanda tangan digital komersial, sehingga Windows SmartScreen menampilkan peringatan untuk aplikasi baru. Klik **More info → Run anyway**.
> Untuk memastikan file tidak berubah, bandingkan hash-nya dengan yang tercantum di halaman [Releases](https://github.com/ihsanamiruddinn/SonicDeckPro/releases):
> ```powershell
> Get-FileHash .\SonicDeckPro-win-x64.zip -Algorithm SHA256
> ```

## Panduan Penggunaan

### Mulai cepat (3 langkah)

1. **Atur routing perangkat audio.** Pada bilah atas **SonicDeck Pro**, pilih **Mic Input** (mikrofon fisik Anda), **Virtual Bus 1** (`SonicDeck Virtual Audio`), dan **Monitor Output** (headphone atau speaker Anda).
2. **Pilih efek suara atau soundboard.** Aktifkan salah satu preset pada panel **Real-Time Voice Changer DSP** atau klik / tarik file audio ke salah satu dari 16 slot **Polyphonic Soundboard Matrix**.
3. **Hubungkan ke aplikasi target.** Buka Discord, Roblox, OBS Studio, atau game Anda, lalu ubah perangkat **Input / Microphone** menjadi **`Microphone (SonicDeck Virtual Audio)`**.

### Menyalurkan Audio Aplikasi (Audio App)

1. Klik dropdown **Audio App** di bilah atas, lalu pilih aplikasi yang audionya ingin dikirim ke mikrofon virtual (misalnya Google Chrome atau Spotify).
2. Atur volume dan tombol **ACTIVE / MUTED** pada channel **Audio App** di panel **Dual-Bus Console Mixer** sebelah kiri.

### Mengatur Volume, Trim & Hotkey Pad

1. Arahkan kursor ke slider volume di dalam pad lalu putar **Scroll Wheel** mouse untuk menaikkan atau menurunkan volume dengan cepat (`0%–250%`), atau klik ikon speaker pada pad untuk *Mute / 100%*.
2. Klik ikon **Slider** di pojok kanan atas pad untuk mengatur nama, warna, wilayah potong (**Sample Trim Region**), mode pengulangan (**Loop**), serta **Global Hotkey Shortcut**.

### Pintasan & Kontrol Cepat

| Tombol / Aksi | Fungsi |
| :---: | :--- |
| **Ctrl + Numpad 1–4** | Memicu Pad #01 hingga #04 secara instan (bawaan, dapat diubah per-pad) |
| **Scroll Wheel (pada Pad)** | Mengatur volume pad secara cepat (`±5%`) |
| **Klik Ikon Speaker Pad** | Beralih cepat antara Mute (`0%`) dan volume normal (`100%`) |
| **PANIC STOP** | Menghentikan seluruh suara soundboard yang sedang berbunyi seketika |
| **Tutup (X) → System Tray** | Menyembunyikan jendela ke System Tray tanpa menghentikan Voice Changer & Hotkey |

## Tanya Jawab

**Suara saya atau soundboard tidak terdengar oleh orang lain di Discord / Roblox / Game.**
Pastikan status **Virtual Bus 1** di bagian atas aplikasi menunjukkan **`WDM Active`** (hijau) dan Anda telah memilih **`Microphone (SonicDeck Virtual Audio)`** sebagai perangkat input di pengaturan suara Windows maupun di dalam aplikasi target.

**Saya mendengar suara saya sendiri menggema (double) di headphone.**
Matikan tombol **HEAR ON** pada channel **Mic + Voice FX** di sidebar mixer sebelah kiri. Tombol tersebut hanya digunakan untuk mengecek hasil efek suara mikrofon Anda secara langsung.

**Global Hotkey tidak merespons saat bermain game dalam mode Fullscreen.**
Pastikan game berjalan dalam mode *Windowed* atau *Borderless Windowed*. Jika game dijalankan sebagai Administrator, jalankan juga `SonicDeck Pro.exe` sebagai Administrator (klik kanan → *Run as administrator*).

**Windows Defender menandai file .exe atau driver virtual.**
Aplikasi yang menggunakan *low-level keyboard hook* (`WH_KEYBOARD_LL`) untuk pintasan global serta memasang driver virtual WDM terkadang memicu deteksi *false positive* pada antivirus. Pastikan Anda mengunduh hanya dari halaman Releases resmi repositori ini.

## Privasi

- Pemrosesan suara mikrofon, efek DSP, dan *loopback* audio aplikasi berjalan **100% secara lokal (real-time offline)** di komputer Anda.
- Aplikasi tidak merekam, menyimpan, maupun mengirim data suara atau informasi pribadi ke server mana pun. Koneksi internet hanya digunakan secara opsional saat Anda membuka browser **MyInstants ID** atau memasang driver virtual.

## Penafian

Perangkat lunak ini disediakan **apa adanya, tanpa jaminan apa pun**. Gunakan fitur pengubah suara, soundboard, dan penyaluran audio secara bijak serta patuhi ketentuan layanan masing-masing platform komunikasi maupun game. **Penggunaan sepenuhnya menjadi tanggung jawab Anda.**

## Lisensi

Hak cipta © 2026 ihsanamiruddinn. Gratis untuk penggunaan pribadi, tidak boleh didistribusikan ulang atau diperjualbelikan tanpa izin. Selengkapnya di [LICENSE](LICENSE).