SELECT
  COUNT(CASE WHEN estado = 'completada' THEN 1 END) AS cantidad,
  COUNT(CASE WHEN estado = 'cancelada' THEN 1 END) AS canceladas,
  COALESCE(SUM(CASE WHEN estado = 'completada' THEN total_centavos ELSE 0 END), 0) AS total_centavos,
  COALESCE(SUM(CASE WHEN estado = 'completada' AND metodo_pago = 'efectivo' THEN total_centavos ELSE 0 END), 0) AS efectivo_centavos,
  COALESCE(SUM(CASE WHEN estado = 'completada' AND metodo_pago = 'tarjeta' THEN total_centavos ELSE 0 END), 0) AS tarjeta_centavos,
  COALESCE(SUM(CASE WHEN estado = 'completada' AND metodo_pago = 'transferencia' THEN total_centavos ELSE 0 END), 0) AS transferencia_centavos
FROM ventas
WHERE date(fecha, '-6 hours') BETWEEN ? AND ?
