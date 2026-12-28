SELECT l.id, l.producto_id, p.nombre AS producto_nombre, l.numero_lote,
       l.fecha_caducidad, l.cantidad_actual
FROM lotes l
INNER JOIN productos p ON p.id = l.producto_id
WHERE p.activo = 1 AND l.cantidad_actual > 0
ORDER BY p.nombre ASC, l.fecha_caducidad ASC
