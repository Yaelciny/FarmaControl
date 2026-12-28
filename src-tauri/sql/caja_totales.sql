SELECT
  COALESCE(SUM(CASE WHEN metodo_pago = 'efectivo' THEN total_centavos ELSE 0 END), 0) AS ventas_efectivo_centavos,
  COALESCE(SUM(CASE WHEN metodo_pago = 'tarjeta' THEN total_centavos ELSE 0 END), 0) AS ventas_tarjeta_centavos,
  COALESCE(SUM(CASE WHEN metodo_pago = 'transferencia' THEN total_centavos ELSE 0 END), 0) AS ventas_transferencia_centavos,
  COALESCE(SUM(total_centavos), 0) AS total_ventas_centavos
FROM ventas
WHERE estado = 'completada'
  AND datetime(fecha) >= datetime(?)
