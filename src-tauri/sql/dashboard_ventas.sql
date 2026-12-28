SELECT id, fecha, total_centavos, metodo_pago
FROM ventas
WHERE estado = 'completada'
ORDER BY fecha DESC, id DESC
LIMIT 5
