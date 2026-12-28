import { invoke } from "@tauri-apps/api/core"
import type { FarmaControlAPI } from "./api"

async function solicitar<T>(operacion: string, datos?: unknown): Promise<T> {
  try {
    return await invoke<T>("farmacia", { operacion, datos: datos ?? null })
  } catch (error) {
    throw new Error(typeof error === "string" ? error : String(error), {
      cause: error
    })
  }
}

const api: FarmaControlAPI = {
  productos: {
    listar: () => solicitar("productos:listar"),
    crear: (datos) => solicitar("productos:crear", datos),
    actualizar: (datos) => solicitar("productos:actualizar", datos),
    cambiarEstado: (id, activo) =>
      solicitar("productos:cambiar-estado", { id, activo }),
    eliminar: (id) => solicitar("productos:eliminar", id)
  },
  proveedores: {
    listar: () => solicitar("proveedores:listar"),
    crear: (datos) => solicitar("proveedores:crear", datos),
    actualizar: (datos) => solicitar("proveedores:actualizar", datos),
    cambiarEstado: (id, activo) =>
      solicitar("proveedores:cambiar-estado", { id, activo }),
    eliminar: (id) => solicitar("proveedores:eliminar", id)
  },
  entradas: {
    listar: () => solicitar("entradas:listar"),
    crear: (datos) => solicitar("entradas:crear", datos),
    crearMultiple: (datos) => solicitar("entradas:crear-multiple", datos),
    actualizar: (datos) => solicitar("entradas:actualizar", datos),
    cancelar: (id) => solicitar("entradas:cancelar", id)
  },
  salidas: {
    listar: () => solicitar("salidas:listar"),
    lotesDisponibles: () => solicitar("salidas:lotes-disponibles"),
    crear: (datos) => solicitar("salidas:crear", datos)
  },
  ventas: {
    productos: (termino) => solicitar("ventas:productos", termino),
    crear: (datos) => solicitar("ventas:crear", datos),
    listar: () => solicitar("ventas:listar"),
    detalle: (id) => solicitar("ventas:detalle", id),
    cancelar: (id) => solicitar("ventas:cancelar", id)
  },
  dashboard: {
    resumen: () => solicitar("dashboard:resumen"),
    alertas: () => solicitar("dashboard:alertas")
  },
  caja: {
    estado: () => solicitar("caja:estado"),
    abrir: (fondo) => solicitar("caja:abrir", fondo),
    cerrar: (datos) => solicitar("caja:cerrar", datos),
    historial: () => solicitar("caja:historial")
  },
  reportes: { resumen: (datos) => solicitar("reportes:resumen", datos) },
  auth: {
    estado: () => solicitar("auth:estado"),
    configurar: (password) => solicitar("auth:configurar", password),
    iniciar: (password) => solicitar("auth:iniciar", password),
    cambiar: (datos) => solicitar("auth:cambiar", datos)
  },
  busqueda: { global: (termino) => solicitar("busqueda:global", termino) },
  respaldo: {
    crear: () => solicitar("respaldo:crear"),
    restaurar: () => solicitar("respaldo:restaurar")
  }
}

window.api = api
