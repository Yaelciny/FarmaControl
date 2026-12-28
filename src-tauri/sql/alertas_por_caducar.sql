SELECT l.id AS lote_id, l.producto_id, p.nombre AS producto_nombre,
       l.numero_lote, l.fecha_caducidad, l.cantidad_actual AS cantidad
FROM lotes l
INNER JOIN productos p ON p.id = l.producto_id
WHERE p.activo = 1
  AND l.cantidad_actual > 0
  AND date(l.fecha_caducidad) BETWEEN date('now', '-6 hours')
      AND date('now', '-6 hours', '+30 days')
ORDER BY date(l.fecha_caducidad) ASC, p.nombre ASC
