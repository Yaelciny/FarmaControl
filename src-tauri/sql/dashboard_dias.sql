SELECT date(fecha, '-6 hours') AS fecha, COUNT(*) AS cantidad,
       COALESCE(SUM(total_centavos), 0) AS total_centavos
FROM ventas
WHERE estado = 'completada'
  AND date(fecha, '-6 hours') BETWEEN date('now', '-6 hours', '-6 days')
      AND date('now', '-6 hours')
GROUP BY date(fecha, '-6 hours')
ORDER BY fecha ASC
