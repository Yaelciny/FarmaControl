SELECT
  (SELECT COUNT(*) FROM productos WHERE activo = 1) AS productos_activos,
  (SELECT COUNT(*) FROM (
     SELECT p.id, p.stock_minimo, COALESCE(SUM(l.cantidad_actual), 0) AS stock_actual
     FROM productos p
     LEFT JOIN lotes l ON l.producto_id = p.id
     WHERE p.activo = 1
     GROUP BY p.id
     HAVING stock_actual > 0 AND stock_actual <= stock_minimo
   )) AS stock_bajo,
  (SELECT COUNT(*) FROM (
     SELECT p.id, COALESCE(SUM(l.cantidad_actual), 0) AS stock_actual
     FROM productos p
     LEFT JOIN lotes l ON l.producto_id = p.id
     WHERE p.activo = 1
     GROUP BY p.id
     HAVING stock_actual = 0
   )) AS agotados,
  (SELECT COUNT(*) FROM lotes l
   INNER JOIN productos p ON p.id = l.producto_id
   WHERE p.activo = 1 AND l.cantidad_actual > 0
     AND date(l.fecha_caducidad) < date('now', '-6 hours')) AS lotes_caducados,
  (SELECT COUNT(*) FROM lotes l
   INNER JOIN productos p ON p.id = l.producto_id
   WHERE p.activo = 1 AND l.cantidad_actual > 0
     AND date(l.fecha_caducidad) BETWEEN date('now', '-6 hours')
         AND date('now', '-6 hours', '+30 days')) AS lotes_por_caducar
