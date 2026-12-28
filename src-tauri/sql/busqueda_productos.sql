SELECT p.id AS producto_id, p.nombre, p.codigo_barras,
       p.categoria, p.presentacion, p.stock_minimo,
       p.precio_venta_centavos,
       COALESCE(SUM(l.cantidad_actual), 0) AS stock_actual
FROM productos p
LEFT JOIN lotes l ON l.producto_id = p.id
WHERE p.activo = 1
  AND (p.nombre LIKE ? OR p.codigo_barras LIKE ?
    OR p.categoria LIKE ? OR p.presentacion LIKE ?)
GROUP BY p.id
ORDER BY p.nombre ASC
LIMIT 8
