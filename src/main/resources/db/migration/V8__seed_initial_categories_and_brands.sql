-- =============================================================================
-- V8__seed_initial_categories_and_brands.sql
-- Seed legitimate initial store categories and brands
-- Idempotent: Uses WHERE NOT EXISTS to avoid duplicate entries
-- =============================================================================

-- 1. Categories
INSERT INTO categories (name, status, created_at, updated_at)
SELECT c.name, 'ACTIVE', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP
FROM (VALUES
    ('Travel Bags'),
    ('School Bags'),
    ('Laptop Bags'),
    ('Raincoats'),
    ('Wallets'),
    ('Accessories'),
    ('Belts'),
    ('Purses & Handbags')
) AS c(name)
WHERE NOT EXISTS (
    SELECT 1 FROM categories existing WHERE LOWER(existing.name) = LOWER(c.name)
);

-- 2. Brands
INSERT INTO brands (name, status, created_at, updated_at)
SELECT b.name, 'ACTIVE', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP
FROM (VALUES
    ('American Tourister'),
    ('Skybags'),
    ('Wildcraft'),
    ('Safari'),
    ('VIP'),
    ('Zeel'),
    ('Duckback')
) AS b(name)
WHERE NOT EXISTS (
    SELECT 1 FROM brands existing WHERE LOWER(existing.name) = LOWER(b.name)
);
