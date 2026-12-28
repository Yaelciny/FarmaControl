SELECT dv.id, p.nombre AS producto_nombre, dv.cantidad,
       dv.precio_unitario_centavos, dv.subtotal_centavos,
       l.numero_lote, dvl.cantidad AS cantidad_lote
FROM detalle_ventas dv
INNER JOIN productos p ON p.id = dv.producto_id
LEFT JOIN detalle_venta_lotes dvl ON dvl.detalle_venta_id = dv.id
LEFT JOIN lotes l ON l.id = dvl.lote_id
WHERE dv.venta_id = ?
ORDER BY dv.id ASC, dvl.id ASC
