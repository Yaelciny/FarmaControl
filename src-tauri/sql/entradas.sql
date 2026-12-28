SELECT m.id, m.id AS movimiento_id, l.id AS lote_id, m.fecha, m.cantidad, m.costo_unitario_centavos,
       l.numero_lote, l.fecha_llegada, l.fecha_caducidad,
       p.id AS producto_id, p.nombre AS producto_nombre,
       pr.id AS proveedor_id, pr.nombre AS proveedor_nombre,
       l.cantidad_actual AS stock_lote_actual,
       m.cancelado,
       CASE WHEN EXISTS (
         SELECT 1 FROM movimientos m2
         WHERE m2.lote_id = l.id AND m2.tipo <> 'entrada'
       ) THEN 1 ELSE 0 END AS tiene_salidas
FROM movimientos m
INNER JOIN lotes l ON l.id = m.lote_id
INNER JOIN productos p ON p.id = l.producto_id
LEFT JOIN proveedores pr ON pr.id = l.proveedor_id
WHERE m.tipo = 'entrada'
ORDER BY m.fecha DESC, m.id DESC
