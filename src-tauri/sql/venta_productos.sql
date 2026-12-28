SELECT p.id, p.nombre, p.codigo_barras, p.presentacion, p.precio_venta_centavos,
       COALESCE(SUM(CASE WHEN l.fecha_caducidad >= ? THEN l.cantidad_actual ELSE 0 END), 0) AS stock_actual
FROM productos p
LEFT JOIN lotes l ON l.producto_id = p.id
WHERE p.activo = 1
  AND (p.nombre LIKE ? OR COALESCE(p.codigo_barras, '') LIKE ? OR COALESCE(p.categoria, '') LIKE ?)
 GROUP BY p.id
ORDER BY p.nombre ASC
LIMIT 30
