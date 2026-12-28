SELECT m.id, m.fecha, m.tipo, m.cantidad, m.motivo AS observacion,
       CASE
         WHEN m.motivo LIKE 'Daño:%' THEN 'danado'
         WHEN m.motivo = 'Caducidad' OR m.motivo LIKE 'Caducidad:%' THEN 'caducado'
         WHEN m.motivo LIKE 'Pérdida:%' THEN 'perdido'
         WHEN m.motivo = 'Otro' OR m.motivo LIKE 'Otro:%' THEN 'otro'
         WHEN m.tipo = 'devolucion' THEN 'devolucion'
         ELSE 'ajuste'
       END AS motivo,
       p.nombre AS producto_nombre, l.numero_lote, l.fecha_caducidad
FROM movimientos m
INNER JOIN lotes l ON l.id = m.lote_id
INNER JOIN productos p ON p.id = l.producto_id
WHERE m.tipo IN ('merma', 'ajuste_salida', 'devolucion')
ORDER BY m.fecha DESC, m.id DESC
