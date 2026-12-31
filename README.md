<h1 align="center">TetraMesh</h1>

<p align="center"><strong>Secure two-way compute sharing between your Android phone and PC — over Wi-Fi or USB.</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2021-000000?style=flat&logo=rust" alt="Rust 2021 edition">
  <img src="https://img.shields.io/badge/Android-8.0%2B%20·%20arm64--v8-3DDC84?style=flat&logo=android&logoColor=white" alt="Android 8.0+ arm64-v8a">
  <img src="https://img.shields.io/badge/Security-mutual%20TLS%201.3-2ea44f?style=flat" alt="Mutual TLS 1.3">
  <img src="https://img.shields.io/badge/version-0.3.0-blue?style=flat" alt="Version 0.3.0">
  <img src="https://img.shields.io/badge/license-MIT-green?style=flat" alt="MIT license">
  <img src="https://img.shields.io/badge/status-experimental%20prototype-orange?style=flat" alt="Experimental prototype">
</p>

<p align="center">
  <img src="TetraMesh-TetraKernel.png" alt="TetraMesh × TetraKernel Simple Mode dashboard connected to an Android phone over USB" width="900">
</p>

> **TetraMesh Simple Mode** turns an Android phone and a PC into a two-way compute mesh. The Android app is deliberately tiny — two switches (**Boost over Wi-Fi** and **Boost over USB**), live shared phone + PC resources, and verified boost results in both directions. No Bluetooth, no cloud, no root.

<p align="center">
  <a href="TetraMesh.apk"><b>⬇️ Download TetraMesh.apk (v0.3.0 · arm64-v8a · 4.39 MB)</b></a>
</p>

## Table of contents

- [What it does](#what-it-does)
- [Features](#features)
- [Screenshots](#screenshots)
- [Architecture](#architecture)
- [How it works](#how-it-works)
- [Quick start](#quick-start)
- [Using the app](#using-the-app)
- [Allowlisted workloads](#allowlisted-workloads)
- [Building from source](#building-from-source)
- [Configuration](#configuration)
- [Tests & benchmarks](#tests--benchmarks)
- [Project layout](#project-layout)
- [Security model](#security-model)
- [Status & honest limitations](#status--honest-limitations)
- [Documentation](#documentation)
- [License](#license)

## What it does

TetraMesh shares compute **both ways** between an Android phone and a PC:

- **Phone → PC** — the phone sends verified warmup/compute jobs to the PC worker over a mutual-TLS TMP session.
- **PC → Phone** — the PC coordinator connects back to the phone worker and sends verified warmup/compute jobs automatically.
- **Pair without USB (QR code)** — the desktop dashboard shows its pairing QR code. Tap **Scan PC QR code** in the Android app to pin the PC certificate and pair over Wi-Fi without plugging in USB.
- **Wi-Fi** — QR pairing, LAN discovery via UDP broadcast (`15560`), pairing over HTTP (`15557`), and mutual-TLS TMP on TCP `15558` (PC worker) / `15555` (phone worker). Routed/Tailscale networks can be used with an optional manual PC address.
- **USB** — the PC helper bridges both devices with ADB (`adb forward` / `adb reverse`), auto-launches/auto-pairs the phone, and runs the same two-way boost jobs. Both sides remember Wi-Fi endpoints learned during USB pairing so syncing continues over Wi-Fi after USB is unplugged.
- **Shared resources** — both UIs show measured phone/PC CPU cores, memory, total cluster resources, and the last verified job in both directions.
- **Persistent pairing** — each side keeps its Ed25519 identity and pinned peer certificates on disk, so a paired phone and PC reconnect after restarts without re-pairing.

## Features

| Area | What you get |
| --- | --- |
| **Simple Mode UI** | Two switches: **Boost over Wi-Fi** and **Boost over USB**; live shared resources; verified job counts and summaries in both directions. |
| **Continuous Wi-Fi boost** | Auto-boost retries every ~5 s while Wi-Fi boost is on, remembers the PC address and pairing key, and persists job counts across restarts. |
| **Transports** | Wi-Fi (desktop QR pairing + UDP discovery + HTTP pairing + mutual-TLS TMP) and USB (ADB forward/reverse with automatic Wi-Fi sync). The camera is used only for QR pairing; no Bluetooth, location, contacts, or storage permissions. |
| **Security** | TLS 1.3 mutual authentication with exact Ed25519 certificate pinning, TMP replay protection, 64 MiB message cap, bounded zlib, allowlisted workloads only, resource budgets, and device revocation. |
| **Native runtime** | Rust workspace: 8 crates covering core models, transport, scheduler, runtime executor, Android worker, desktop coordinator, benchmarks, and fuzzing. |
| **Workloads** | 23 deterministic, allowlisted operations — linear algebra, hashing/checksums, compression, tensor/image preprocessing, and tokenization. No arbitrary remote code execution. |
| **Tetra-Lang phase integration** | Build-time integration with the unmodified Tetra-Lang compiler: phase state machine, phase-bound fold/unfold handles, and labeled superpose. |
| **TetraKernel (optional)** | Dynamic `dlopen` integration with kill-switch (`TK_DISABLE` / `TK_ENABLE`), arena/ring/memo/batch ops, and silent software fallback. |
| **Ollama routing (optional)** | Complete-request routing across multiple Ollama endpoints with measured health/RTT, failover, and per-endpoint concurrency limits. Not model sharding or kernel acceleration. |
| **Observability** | Remote CPU/per-core, memory, network, battery, thermal, RTT, and job telemetry — measured values only, with honest `Unknown`/`Unavailable` states. |

## Screenshots

| Simple Mode dashboard (phone + PC resources) | TetraKernel × TetraMesh Elite Dashboard |
| --- | --- |
| <img src="TetraMesh-TetraKernel.png" alt="TetraMesh Simple Mode dashboard" width="480"> | <img src="elitedash.png" alt="TetraKernel × TetraMesh Elite Dashboard" width="480"> |

## Architecture

```mermaid
flowchart LR
    subgraph Phone["Android phone"]
        UI["Jetpack Compose UI<br/>Simple Mode"]
        KT["Kotlin services<br/>PeerBoostManager · WorkerRuntime"]
        JNI["JNI bridge"]
        AW["Rust worker<br/>tetramesh-android"]
        UI --> KT --> JNI --> AW
    end

    subgraph PC["PC — Linux / Windows"]
        DASH["Launcher dashboard<br/>127.0.0.1:38421"]
        COORD["Rust coordinator<br/>tetramesh-desktop"]
        SCHED["PhaseLink scheduler"]
        RT["Runtime executor<br/>23 allowlisted workloads"]
        DASH --> COORD --> SCHED --> RT
    end

    AW <-->|"Wi-Fi: mutual-TLS TMP<br/>TCP 15558 / 15555"| COORD
    AW <-->|"USB: ADB forward/reverse<br/>TCP 15555 / 15557"| COORD
    COORD -.->|"UDP 15560 discovery<br/>HTTP 15557 pairing"| AW
```

TetraMesh is organised into six layers:

1. **Tetra phase orchestration** — software-defined phase lifecycle (`IDLE → DISCOVERY → AUTH → NEGOTIATE → … → COMPLETE`), fold/unfold handles, superpose.
2. **Distributed workload scheduler** — capability broker, cost model, adaptive scheduling from measured outcomes, recovery.
3. **Secure communication fabric** — mutual-TLS sessions, TMP MessagePack framing, Wi-Fi and USB transports, failover.
4. **Cross-platform native runtime** — Rust executor for allowlisted workloads, optional TetraKernel integration, Android JNI.
5. **Permission & security broker** — allowlist enforcement, pairing/trust store, optional Shizuku telemetry bridge.
6. **Telemetry & UI** — token-gated loopback dashboard, embedded launcher UI, Tauri/React mirror, Android Compose UI.

## How it works

### Wi-Fi boost

1. The PC helper (`tetramesh-launcher`) starts a **UDP discovery responder on `15560`**, a **pairing/discovery HTTP server on `15557`**, and a **mutual-TLS TMP PC worker on `15558`**.
2. Pair without USB by scanning the desktop QR code in the Android app, or let the phone discover the PC on the LAN (or use the optional manual **PC address**). Either way the phone verifies the fingerprint, pins the PC certificate, and posts its own pairing key back.
3. The phone sends a verified warmup/compute job **phone → PC** to TCP `15558` and checks the result checksum.
4. The PC coordinator connects back to the phone worker on TCP `15555` and sends a verified job **PC → phone** automatically.
5. Pairing is open for **5 minutes** after launch (or via **Open Pairing (5 min)** / **Pair Phone** on the desktop dashboard). Already-trusted device IDs may re-pair with a new certificate at any time.

### USB boost

1. Connect the phone with USB debugging enabled.
2. The PC helper sets up ADB forwarding/reverse (`adb reverse tcp:15557`, `adb forward tcp:15555/15556`), starts the app if needed, fetches the phone pairing envelope over loopback, pins it, and connects over mutual-TLS TMP.
3. The phone can also call the PC's allowlisted `/api/peer_boost` endpoint over the reverse tunnel.
4. Both directions run the same verified boost jobs and report measured results in the UIs. The phone learns the PC's LAN/VPN addresses over USB and immediately syncs over Wi-Fi; the desktop keeps the phone's Wi-Fi endpoint for automatic reconnect after USB is unplugged.

### Identity & trust

- Each side generates and persists an **Ed25519 identity** and pinned peer certificates on disk.
- TLS 1.3 mutual authentication uses **exact SHA-256 certificate fingerprint pinning** (no CA hierarchy).
- TMP enforces protocol version, recipient, session ID, and monotonic sequence numbers to reject replay, duplicate, and gap messages.
- Revoking a device removes its pinned certificate, drops the live session, and deregisters it from the scheduler.

## Quick start

### Option A — use the prebuilt Android APK

The repository includes the latest release APK:

| | |
| --- | --- |
| **File** | [`TetraMesh.apk`](TetraMesh.apk) |
| **Version** | 0.3.0 (versionCode 3) |
| **ABI** | arm64-v8a |
| **Size** | 4,392,081 bytes (≈ 4.39 MB) |
| **SHA-256** | `e25e1e0f6927eb901edd909265e4619068945806f9360c27f9a47f9dd22bf49a` |
| **Signing** | Debug-key signed (upgrades an existing debug install of the same app ID) |

```bash
adb install -r TetraMesh.apk
```

### Option B — build the desktop helper from source

Requires Rust stable with Cargo:

```bash
cargo build --release -p tetramesh-desktop --bin tetramesh-launcher
./target/release/tetramesh-launcher --no-browser
```

Or install user-locally (no sudo, no system changes):

```bash
bash scripts/install_desktop_integration.sh
tetramesh --no-browser
```

The launcher prints the local dashboard URL with its per-launch token and the LAN addresses it is listening on. See [Configuration](#configuration) for ports and environment variables.

## Using the app

1. **Start the PC helper** (`tetramesh-launcher`, or `tetramesh` after the install script). The dashboard opens on `127.0.0.1:38421` with a random per-launch token and shows the **Pair without USB** QR code (press **Open Pairing (5 min)** if the window expired).
2. **Open TetraMesh on the phone** on the same Wi-Fi network — or enter the PC address in the optional **PC address** field for routed/Tailscale networks.
3. **Tap Scan PC QR code** in the app and scan the desktop QR code to pair without USB; the first two-way boost runs automatically. Leaving Boost over Wi-Fi ON also lets the phone discover the PC automatically.
4. **Plug in USB and enable USB debugging** to use **Boost over USB**. The PC helper automatically sets up ADB forwarding/reverse, launches/pairs the phone, and syncs both directions. Both sides remember Wi-Fi endpoints so syncing continues over Wi-Fi after USB is unplugged.

Both UIs show measured phone/PC CPU cores, memory, cluster totals, and the last verified job in each direction. If a device disconnects, it is marked offline, its worker is deregistered, and historical counters are preserved until reconnect.

## Allowlisted workloads

TetraMesh never executes arbitrary remote code. Only these 23 deterministic operations are allowed:

| Category | Operations |
| --- | --- |
| **Linear algebra** | `matrix_mul` (blocked/tiled), `matrix_add`, `vector_dot`, `vector_norm` |
| **Hashing & checksums** | `blake3`, `sha256`, `sha256_batch`, `checksum_verify` |
| **Compression** | `gzip_compress`, `gzip_decompress`, `zlib_compress`, `zlib_decompress` |
| **Tensors & images** | `tensor_reshape`, `tensor_slice`, `tensor_normalize`, `normalize_minmax`, `normalize_zscore`, `image_resize`, `image_filter`, `image_to_tensor`, `augment_image`, `batch_pad` |
| **Tokenization** | `tokenize_text` |

Workloads are defined in [`resources/workload_registry.json`](resources/workload_registry.json) with input/memory/output/CPU budgets. Results are verified by checksum and, for combined execution, bit-for-bit against the local reference.

## Building from source

### Prerequisites

- **Rust** stable with Cargo (2021 edition workspace)
- **Android builds:** Android SDK, NDK `26.1.10909125`, JDK 17, `aarch64-linux-android` Rust target
- **Desktop Tauri frontend (optional):** Node.js 18+ and npm, plus Tauri system WebView dependencies
- **Python 3** for benchmark/validation scripts

### Android APK

```bash
# 1. Build the arm64 native worker (JNI)
export ANDROID_NDK_HOME=$HOME/android-dev/android-sdk/ndk/26.1.10909125
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER
export AR_aarch64_linux_android=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar
cargo build -p tetramesh-android --target aarch64-linux-android --release --features jni-bridge
cp target/aarch64-linux-android/release/libtetramesh.so android/app/src/main/jniLibs/arm64-v8a/

# 2. Build the APK (release is R8-minified, ~4.4 MB, debug-key signed)
cd android
./gradlew assembleRelease
# -> app/build/outputs/apk/release/app-release.apk
# debug alternative: ./gradlew assembleDebug
```

Alternatively, with `cargo-ndk`:

```bash
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release
```

### Desktop helper

```bash
cargo build --release -p tetramesh-desktop --bin tetramesh-launcher
./target/release/tetramesh-launcher --no-browser
```

### Tauri desktop frontend (optional)

```bash
cd desktop
npm install
npm run tauri dev    # development
npm run tauri build  # bundles
```

### User-local desktop integration

```bash
bash scripts/install_desktop_integration.sh
```

Installs the launcher to `~/.local/lib/tetramesh/tetramesh-launcher`, a `tetramesh` wrapper in `~/.local/bin`, an icon, a desktop entry, and an application-menu entry. Uninstall by removing those paths (see [`docs/desktop_integration.md`](docs/desktop_integration.md)).

## Configuration

### Ports

| Port | Protocol | Purpose |
| --- | --- | --- |
| `38421` | TCP (loopback only) | Local dashboard; every API request requires the per-launch token (`?token=` or `X-Tetramesh-Token`) |
| `15557` | TCP | Wi-Fi pairing/discovery HTTP (`/api/pairing_public`, `/api/pair_phone`) and USB reverse tunnel |
| `15558` | TCP | Mutual-TLS TMP PC worker |
| `15555` | TCP | Mutual-TLS TMP phone worker |
| `15560` | UDP | Wi-Fi discovery broadcast responder |

### Environment variables

| Variable | Purpose |
| --- | --- |
| `TK_DISABLE=1` | Disable TetraKernel and force the pure-Rust software fallback |
| `TK_ENABLE=1` | Enable TetraKernel when available |
| `TETRAMESH_TETRAKERNEL_PATH` | Path to `libtetrakernel.so` |
| `TETRAMESH_OLLAMA_ENDPOINTS` | Comma-separated `name=url` or `url` Ollama endpoints |
| `TETRAMESH_OLLAMA_ENDPOINT` | Single Ollama endpoint fallback (default local Ollama) |
| `TETRAMESH_OLLAMA_ROUTING` | `latency` (default), `round_robin`, or `ordered` |
| `TETRAMESH_OLLAMA_MAX_CONCURRENCY` | Per-endpoint in-flight request limit |
| `TETRAMESH_OLLAMA_PROBE_TTL_MS` | Health/RTT probe cache lifetime |
| `TETRAMESH_STATE_PATH` / `TETRAMESH_DEVICE_ID` | Override launcher state path / device ID |

## Tests & benchmarks

### Host test suite

```bash
cargo test --workspace
# last recorded full run: 287 passed, 0 failed
```

Real-TLS loopback integration tests cover mutual-TLS TMP sessions, pairing, capability negotiation, remote dispatch, checksum verification, revocation, disconnect/reconnect, combined execution, and failure recovery — no phone required.

```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p tetramesh-fuzz -- 10000   # 10,000 deterministic corpus iterations
```

### Real two-way Wi-Fi test against a running PC helper

```bash
cargo build -p tetramesh-android --example peer_client
PHONE_ADVERTISE_IP=<phone-wifi-ip> cargo run -p tetramesh-android --example peer_client -- \
  http://<pc-ip>:15557 /tmp/phone-peer-test 0.0.0.0:15559 45
```

The client pairs with the PC, verifies **phone → PC** jobs, keeps its worker listener up, and reports **PC → phone** jobs completed by the PC helper.

### Benchmarks

Measured results and methodology live in [`docs/benchmarks.md`](docs/benchmarks.md). Run the host suite with:

```bash
cargo run --release -p tetramesh-bench
scripts/run_benchmarks.sh --quick
```

Honest summary of the latest recorded physical-device run (Samsung SM-S901W, Android 16, arm64-v8a, USB, 512×512 `matrix_mul`, 3-run median):

| Mode | Wall time | Notes |
| --- | ---: | --- |
| Local only | 44.97 ms | Baseline on the PC |
| Remote only | 342.00 ms | Worker execution 44 ms; dispatch/transfer overhead ≈ 298 ms → **0.131×** |
| Combined | 241.51 ms | Local half 28.88 ms + remote half 240.13 ms → **0.186×** |

All checksums verified and combined output matched local bit-for-bit. **No speedup is claimed:** for this workload, USB/TMP/TLS overhead dominates. The benchmark harness is intentionally explicit about local, worker-exec, dispatch/transfer, verification, and orchestration times.

## Project layout

```text
TetraMesh/
├── android/                      # Android app (Kotlin + Compose + Rust JNI)
│   └── app/src/main/java/com/romainlabs/tetramesh/
│       ├── MainActivity.kt
│       ├── PeerBoostManager.kt   # Wi-Fi discovery, pairing, phone -> PC boost
│       ├── LaptopBoostManager.kt # USB reverse-tunnel phone -> PC boost
│       ├── TransportController.kt
│       ├── TetraMeshWorkerService.kt
│       ├── TetraMeshBridge.kt
│       └── ui/dashboard/         # Simple Mode UI + ViewModel
├── crates/
│   ├── tetramesh-core/           # Shared models, phase engine, Tetra-Lang bridge
│   ├── tetramesh-transport/      # TLS 1.3, pairing, identity, TMP, Wi-Fi/USB
│   ├── tetramesh-scheduler/      # Capability broker, cost model, adaptive scheduling
│   ├── tetramesh-runtime/        # Allowlisted executor, budgets, recovery, TetraKernel
│   ├── tetramesh-android/        # Android worker backend + JNI + outbound peer client
│   ├── tetramesh-desktop/        # PC coordinator, launcher dashboard, Ollama router
│   ├── tetramesh-bench/          # Measured host benchmark harness
│   └── tetramesh-fuzz/           # Deterministic fuzz/property corpus
├── desktop/                      # Tauri 2 + React/TypeScript dashboard mirror
├── docs/                         # Benchmarks, integration, checkpoints, audits
├── parts/                        # Architecture source sections
├── resources/                    # Workload registry + Tetra phase source
├── scripts/                      # Benchmarks, pairing, desktop integration, validation
├── TetraMesh.apk                 # Prebuilt release APK (v0.3.0, arm64-v8a)
├── TetraMesh-TetraKernel.png     # Simple Mode dashboard screenshot
├── elitedash.png                 # Elite dashboard screenshot
├── Tetra_Mesh__Architecture.md   # Full architecture specification
├── Cargo.toml / Cargo.lock       # Rust workspace
└── LICENSE                       # MIT
```

## Security model

- **No root required** on any platform; **no cloud dependency** for operation.
- **No arbitrary remote execution** — only the 23 allowlisted deterministic workloads.
- **Mutual TLS 1.3** with exact certificate pinning on every network path; ALPN `tmp/1.0`.
- **TMP hardening** — MessagePack size limits (64 MiB), bounded zlib inflation (zip-bomb rejection), replay/duplicate/gap rejection, recipient and session checks.
- **Resource budgets** — per-job memory, output, and CPU-time limits enforced on the worker; oversized results rejected on the coordinator.
- **Pairing window** — 5 minutes after launch; pairing can be re-armed explicitly from the loopback dashboard.
- **Device revocation** — removes the pinned certificate, drops the live session, and deregisters the worker.
- **Minimal Android permissions** — `INTERNET`, `FOREGROUND_SERVICE` (+ `DATA_SYNC`), `POST_NOTIFICATIONS`, `WAKE_LOCK`, `ACCESS_NETWORK_STATE`, `ACCESS_WIFI_STATE`, `CHANGE_WIFI_MULTICAST_STATE`, and `CAMERA` (used only to scan the desktop pairing QR code). Bluetooth, location, contacts, and external storage permissions are explicitly removed.
- **Loopback-only dashboard** — `127.0.0.1:38421` with a random per-launch token, compared in constant time.
- **Optional components** — TetraKernel can be disabled with `TK_DISABLE=1`; Shizuku is optional and never required for core functionality.
- **Honest telemetry** — measured values only; unavailable sources report `Unknown`/`Unavailable`.

## Status & honest limitations

TetraMesh is an **experimental research prototype**, not production software.

- **Distributed speedup is not positive yet.** 512×512 `matrix_mul` is currently slower remote-only/combined than local-only because dispatch, transfer, TLS/TMP, and ADB overhead dominate. A transfer-light compute benchmark (e.g. seeded row-digest matrix multiply) is planned.
- **Background CPU throttling:** worker execution drops roughly 10× when the Android app is not in the foreground (~35–44 ms foreground vs ~370–450 ms background for 512×512).
- **Wi-Fi pairing polish:** some timeout/interface-selection edge cases remain on hotspot/VPN networks.
- **Tauri frontend bundle** was not verified in the latest checkpoint (`desktop/node_modules` absent); the pure-Rust launcher UI is the installed/tested path.
- **Ollama inference is not accelerated** by TetraKernel; the router distributes complete requests across endpoints and does not shard models or modify Ollama/kernel internals.
- **Architecture document** is maintained in `Tetra_Mesh__Architecture.md` and `parts/`; see `docs/development_checkpoint.md` and `todo.md` for the current handoff state.

## Documentation

- [`Tetra_Mesh__Architecture.md`](Tetra_Mesh__Architecture.md) — full architecture specification (46 sections, ADRs, revision history)
- [`docs/benchmarks.md`](docs/benchmarks.md) — measured host and physical-device benchmarks
- [`docs/desktop_integration.md`](docs/desktop_integration.md) — desktop launcher/install details
- [`docs/ollama_integration.md`](docs/ollama_integration.md) — Ollama adapter and router notes
- [`docs/development_checkpoint.md`](docs/development_checkpoint.md) — latest verification checkpoint
- [`docs/tetra_benchmark_audit.md`](docs/tetra_benchmark_audit.md) — benchmark audit
- [`docs/proposals/tetra_lang_modifications.md`](docs/proposals/tetra_lang_modifications.md) — Tetra-Lang integration proposals
- [`todo.md`](todo.md) — current Simple Mode handoff TODO
- [`AGENT_PROGRESS.md`](AGENT_PROGRESS.md), [`AGENT_DECISIONS.md`](AGENT_DECISIONS.md), [`AGENT_BLOCKERS.md`](AGENT_BLOCKERS.md) — development log and decisions

## License

[MIT](LICENSE) © 2026 Tetra Contributors

---

<p align="center"><sub>TetraMesh is part of the Tetra research project — see also Tetra-Lang and TetraKernel.</sub></p>
