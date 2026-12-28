SELECT COUNT(*) AS ventas_semana_cantidad,
       COALESCE(SUM(total_centavos), 0) AS ventas_semana_centavos
FROM ventas
WHERE estado = 'completada'
  AND date(fecha, '-6 hours') BETWEEN date('now', '-6 hours', '-6 days')
      AND date('now', '-6 hours')
