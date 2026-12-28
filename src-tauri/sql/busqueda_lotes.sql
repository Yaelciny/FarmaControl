SELECT l.id AS lote_id, l.producto_id, p.nombre,
       l.numero_lote, l.cantidad_actual, l.fecha_caducidad
FROM lotes l
INNER JOIN productos p ON p.id = l.producto_id
LEFT JOIN proveedores pr ON pr.id = l.proveedor_id
WHERE p.activo = 1
  AND (l.numero_lote LIKE ? OR p.nombre LIKE ? OR pr.nombre LIKE ?)
ORDER BY p.nombre ASC, l.fecha_caducidad ASC
LIMIT 8
