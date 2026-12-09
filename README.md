# Horizon Atlas

Mod de mapa interativo no jogo, minimapa com radar de mobs, waypoints e bridge WebMap escrito em **Rust (WASM)** para o **Horizon**, desenvolvido com base no **JourneyMap** / **JourneyMap WebMap**.

> [!IMPORTANT]
> **Compatibilidade obrigatória — Versão específica do Horizon**
>
> | Componente | Versão suportada |
> | :--- | :--- |
> | **Horizon** | **Nightly `2026-11-22` · commit `f1bb66f`** (`f1bb66f353cf67f2aa4665293fc75c8d91186fc7`) |
> | **Minecraft** | `26.3` |
> | **Horizon Mod API** | `0.2` (WASM) |
> | **Versão do Mod** | `1.0.13` (`horizon_atlas`) |
>
> **Aviso:** Este mod foi compilado e testado especificamente para o **Horizon Nightly `2026-11-22` (`f1bb66f`)**. Ele **não funciona em versões mais recentes do Horizon** devido a mudanças de ABI/SDK entre builds.

---

## Recursos

- **Mapa em tela cheia no jogo (`[J]`)**: arraste para mover, scroll para dar zoom, modos **Dia**, **Noite**, **Topo** e **Subterrâneo (Cavernas)**, grade de chunks/regiões e centralização no jogador.
- **Minimapa HUD (`[M]`)**: exibido no canto superior direito com bússola, coordenadas, seta do jogador, waypoints e radar ao vivo.
- **Ícones de Mobs**: 64 rostos de mobs em pixel-art renderizados tanto no minimapa quanto no mapa em tela cheia.
- **Waypoints (`[B]` ou clique direito no mapa)**: crie waypoints coloridos com nome personalizado, teleporte ou remova direto pela interface do mapa.
- **Bridge WebMap opcional (HTTP `:8080`)**: servidor HTTP nativo em Rust para visualizar o mapa em tempo real no navegador (`http://127.0.0.1:8080`).

---

## Instalação rápida (`.hmod`)

1. Certifique-se de estar usando o **Horizon Nightly `2026-11-22` (`f1bb66f`)** (Minecraft `26.3`).
2. Baixe o arquivo `horizon_atlas.hmod` na aba **Releases** deste repositório.
3. Copie `horizon_atlas.hmod` para a pasta de mods do Horizon:
   - Windows: `%APPDATA%\horizon\horizon-mods\horizon_atlas.hmod`
4. Ative o mod no launcher do Horizon (ou adicione `mod.horizon_atlas:true` em `%APPDATA%\horizon\horizon-mods.txt`).
5. Entre no mundo e use:
   - **`J`** — Abrir mapa em tela cheia
   - **`M`** — Mostrar/ocultar minimapa
   - **`B`** — Criar waypoint rápido

---

## Compilar a partir do código-fonte

### Pré-requisitos
- Rust toolchain + `cargo-horizon-mod`
- Checkout local do Horizon exatamente no commit **`f1bb66f353cf67f2aa4665293fc75c8d91186fc7`**

### Build (Windows PowerShell)
```powershell
$env:HORIZON_SRC = "C:\caminho\para\horizon"
powershell -ExecutionPolicy Bypass -File .\scripts\build-all.ps1
```

Os artefatos compilados são gerados em `dist/`:
- `dist\horizon_atlas.hmod` — mod WASM pronto para instalar no Horizon
- `dist\journeymap-webmap-bridge.exe` — bridge HTTP opcional (`http://127.0.0.1:8080`)

### Testes
```powershell
cargo test --workspace
```

---

## Créditos e Inspiração

Este projeto foi desenvolvido com base no **JourneyMap** e **JourneyMap WebMap**, reimplementado em Rust para rodar como mod WASM no Horizon. Todos os direitos do mod original pertencem aos autores do JourneyMap.

---

## Licença

MIT
