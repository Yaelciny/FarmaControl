# Farmacia Medina

Aplicación de escritorio con Tauri, Rust, SQLite y React.

## Desarrollo en Windows

Requiere Node.js, Rust con la cadena MSVC, Visual Studio Build Tools con C++ y el runtime WebView2.

```bash
npm ci
npm run dev
```

## Instalador

```bash
npm run build:win
```

El instalador se guarda en `src-tauri/target/release/bundle/nsis/`.
