SELECT m.id, p.nombre AS producto_nombre, COALESCE(pr.nombre, 'Sin proveedor') AS proveedor_nombre,
       m.cantidad, l.numero_lote, l.fecha_llegada, l.fecha_caducidad
FROM movimientos m
INNER JOIN lotes l ON l.id = m.lote_id
INNER JOIN productos p ON p.id = l.producto_id
LEFT JOIN proveedores pr ON pr.id = l.proveedor_id
WHERE m.tipo = 'entrada' AND m.cancelado = 0
ORDER BY m.fecha DESC, m.id DESC
LIMIT 5
