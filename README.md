# RULE // BREAKER

> **Roguelike táctico de hackeo sistémico en tiempo real para Steam (Windows, macOS Universal y Linux / Steam Deck)**  
> *Real-time systemic rule-hacking tactical roguelike built in pure **Rust + Macroquad** for ultra-low-end PC & Mac hardware.*

[![CI & Steam Multi-OS Builds](https://github.com/gustavopatinot/rule-breaker/actions/workflows/ci.yml/badge.svg)](https://github.com/gustavopatinot/rule-breaker/actions/workflows/ci.yml)

---

## ¿Qué hace innovador a RULE//BREAKER?

En la mayoría de los roguelikes tácticos las reglas del universo son fijas: los muros bloquean, el plasma quema, los enemigos te persiguen y los láseres matan.

En **RULE//BREAKER**, las leyes físicas del tablero y la inteligencia artificial enemiga viven en una **Matriz del Kernel en vivo (`[SUJETO] ==> [COMPORTAMIENTO]`)** que puedes **reescribir en tiempo real (0 turnos consumidos)** gastando **RAM**:

| Regla Base del Kernel | Hackeo en Tiempo Real | Efecto Emergente en el Tablero |
| :--- | :--- | :--- |
| `PLASMA ==> QUEMADURA_2DMG` | `PLASMA ==> PULSO_CURATIVO` | **Spa en el Infierno**: Los charcos mortales pasan a curarte **+2 HP** por turno. |
| `CENTINELAS ==> CAZAR_JUGADOR` | `CENTINELAS ==> CAZAR_ALIADOS` | **Guerra Civil IA**: Los Centinelas recalculan sus vectores al instante y destruyen a las Torretas y Guardianes enemigos. |
| `MUROS ==> BLOQUEO_SOLIDO` | `MUROS ==> FASE_FANTASMA` | **Fantasma / Telefrag**: Camina y dispara a través de paredes; vuelve a activar `SOLIDO` con un enemigo adentro para aplastarlo (**-6 CRUSH**). |
| `MUROS ==> BLOQUEO_SOLIDO` | `MUROS ==> BOMBA_VOLATIL` | **Demolición Lógica**: Cualquier disparo contra un muro detona una explosión **3×3** de 4 DMG. |
| `LASERES ==> IMPACTO_LETAL` | `LASERES ==> PERMUTAR_POS` | **Asesino Cuántico**: Párate sobre plasma mortal y dispara al jefe para intercambiar posiciones y dejarlo atrapado. |
| `LASERES ==> IMPACTO_LETAL` | `LASERES ==> PULSO_CURATIVO` | **Fuego Amigo Curativo**: Los disparos láser de las Torretas enemigas te **curan +2 HP** en vez de herirte. |
| `TORRETAS ==> DISPARAR_LASER` | `TORRETAS ==> SOBRECARGA_AUTO` | **Cortocircuito**: Cada vez que una Torreta intenta disparar, sufre **-2 HP** de sobrecarga. |

Cada cambio en la Matriz recalcula en **< 0.05 ms** las líneas de intención (telegraphs) sobre el tablero para que veas exactamente cómo reaccionará cada enemigo antes de moverte.

---

## Optimizado para Equipos de Bajo Hardware (PC y Mac)

Diseñado desde cero en **Rust + Macroquad** sin motores pesados ni Electron/Chromium:

- **Tamaño del binario nativo**: `~1.5 – 2.5 MB` (un solo ejecutable autocontenido).
- **Consumo de RAM**: `< 30 MB` en ejecución (sin recolector de basura ni pausas de GC).
- **GPU mínima**: OpenGL 2.1 / Metal básico — corre a **60 FPS estables** en laptops antiguas con gráficos integrados (Intel HD 3000/4000, MacBook Air 2012+, netbooks y Steam Deck).
- **Audio 100% Procedural (`src/audio.rs`)**: Sintetizador PCM16 WAV matemático en memoria al arranque (`0 KB` de archivos `.wav`/`.ogg` externos).
- **Modo Bajo Hardware integrado (`[F2]`)**: Desactiva partículas, scanlines CRT y screen-shake con una tecla para máximo ahorro de batería y CPU/GPU.
- **Bilingüe instantáneo (`[L]`)**: Español (`ES`) e Inglés (`EN`) en caliente.

---

## Controles

| Acción | Teclado | Ratón |
| :--- | :--- | :--- |
| **Moverse / Golpe cuerpo a cuerpo** | `W A S D` o `Flechas` | Click Izquierdo en celda adyacente |
| **Disparar Láser** | `Shift + Dirección` o `F` | Click Derecho en línea cardinal (o Click Izq sobre objetivo alineado) |
| **Esperar y Recargar +2 RAM** | `Espacio` | Click sobre tu personaje o botón `+2 RAM` |
| **Seleccionar Ranura del Kernel (1–5)** | Teclas `1` a `5` | Click en la ranura del panel derecho |
| **Reescribir Chip de Regla (0 turnos)** | `Q` / `E` / `Tab` | Click directo en el chip deseado |
| **Cambiar Idioma (ES / EN)** | `L` | Botón `ES/EN [L]` |
| **Modo Bajo Hardware** | `F2` | Botón en menú principal |
| **Silenciar Audio** | `M` | Botón en menú principal |
| **Manual Táctico** | `H` o `F1` | Botón `AYUDA [H]` |

---

## Arquitectura del Proyecto

```text
rule-breaker/
├── Cargo.toml                  # Perfil release LTO + strip (binario diminuto + feature opcional `steam`)
├── src/
│   ├── lib.rs                  # Librería pura y suite de tests deterministas de reglas emergentes
│   ├── rules.rs                # Matriz del Kernel: 5 Sujetos x 15 Comportamientos combinables
│   ├── entities.rs             # Entidades tácticas, intenciones en vivo y mejoras roguelike
│   ├── engine.rs               # Motor táctico por turnos, procgen de 8 sectores y Jefe AEGIS_CORE
│   ├── achievements.rs         # 10 Logros preparados para Steamworks SDK (`ACH_*`)
│   ├── save.rs                 # Persistencia JSON sin dependencias externas (compatible con Steam Cloud)
│   ├── i18n.rs                 # Localización ES / EN en tiempo real
│   ├── audio.rs                # Sintetizador de audio retro-cyber PCM16 WAV en memoria
│   └── main.rs                 # Frontend gráfico 60 FPS en Macroquad
├── steam/
│   ├── app_build.vdf           # Manifiesto maestro SteamPipe
│   ├── depot_windows.vdf       # Depot Windows x64 (.exe)
│   ├── depot_macos.vdf         # Depot macOS Universal (.app Intel + Apple Silicon)
│   ├── depot_linux.vdf         # Depot Linux x64 / Steam Deck
│   ├── package_macos_app.sh    # Empaquetador Universal Binary (lipo x86_64 + arm64)
│   └── steam_appid.txt         # AppID de prueba (480)
└── .github/workflows/ci.yml    # Compilación automática multi-OS + artefactos listos para Steam
```

---

## Compilar y Ejecutar Localmente

### Requisitos
- [Rust](https://rustup.rs/) (`stable`)
- En **Windows** y **macOS**: cero dependencias adicionales (`cargo run --release` funciona directamente).
- En **Ubuntu/Debian Linux**:
  ```bash
  sudo apt-get install libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev pkg-config
  ```

### Comandos
```bash
# Ejecutar suite de pruebas unitarias del motor de reglas
cargo test

# Ejecutar el juego en modo optimizado (60 FPS)
cargo run --release
```

---

## Publicación en Steam (Steamworks / SteamPipe)

1. Cada `git push` ejecuta **GitHub Actions** ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) y genera automáticamente los 3 paquetes nativos listos para descargar desde la pestaña **Actions**:
   - `steam-depot-windows-x64` (`rule-breaker.exe`)
   - `steam-depot-macos-universal` (`RuleBreaker.app` binario universal Intel + M1/M2/M3/M4)
   - `steam-depot-linux-x64` (`rule-breaker` para Linux y Steam Deck)
2. En el portal de **Steamworks Partner**:
   - Reemplaza el `AppID` y `DepotID` en `steam/app_build.vdf`, `steam/depot_*.vdf` y `steam/steam_appid.txt`.
   - Registra las 10 claves de logros definidas en `src/achievements.rs` (`ACH_FIRST_HACK`, `ACH_CIVIL_WAR`, `ACH_PLASMA_SPA`, `ACH_QUANTUM_SWAP`, `ACH_WALL_WALKER`, `ACH_VOLATILE_BLAST`, `ACH_BOSS_SLAYER`, `ACH_UNTOUCHABLE`, `ACH_MAINFRAME_BREAKER`, `ACH_KERNEL_MASTER`).
   - Para activar el desbloqueo nativo contra la API de Valve, compila con `cargo build --release --features steam` y sube los depots con `steamcmd +login <usuario> +run_app_build steam/app_build.vdf +quit`.

---

## Licencia

Distribuido bajo licencia [MIT](LICENSE).
