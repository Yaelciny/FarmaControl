SELECT p.nombre AS producto_nombre,
       SUM(dv.cantidad) AS cantidad,
       SUM(dv.subtotal_centavos) AS total_centavos
FROM detalle_ventas dv
INNER JOIN ventas v ON v.id = dv.venta_id
INNER JOIN productos p ON p.id = dv.producto_id
WHERE v.estado = 'completada'
  AND date(v.fecha, '-6 hours') BETWEEN ? AND ?
GROUP BY dv.producto_id
ORDER BY cantidad DESC, total_centavos DESC
LIMIT 10
