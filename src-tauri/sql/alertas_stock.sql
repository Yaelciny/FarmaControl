SELECT p.id AS producto_id, p.nombre AS producto_nombre,
       p.stock_minimo, COALESCE(SUM(l.cantidad_actual), 0) AS cantidad
FROM productos p
LEFT JOIN lotes l ON l.producto_id = p.id
WHERE p.activo = 1
GROUP BY p.id
HAVING cantidad <= p.stock_minimo
ORDER BY cantidad ASC, p.nombre ASC
