-- Preserva todas as listas e prioriza a ativa mais recente. Em caso de empate, vence o menor ID.
UPDATE setlists SET is_active = 0
WHERE is_active = 1 AND id <> (
    SELECT id FROM setlists WHERE is_active = 1 ORDER BY updated_at DESC, id ASC LIMIT 1
);
UPDATE setlists SET is_active = 1
WHERE NOT EXISTS (SELECT 1 FROM setlists WHERE is_active = 1)
  AND id = (SELECT id FROM setlists ORDER BY updated_at DESC, id ASC LIMIT 1);
CREATE UNIQUE INDEX idx_single_active_setlist ON setlists(is_active) WHERE is_active = 1;
