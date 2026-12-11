-- DB-03: disposable PG18 test against the production pgvector extension version.
-- The actual relation/index are inspected via catalogs; rows exist only in pg_temp.
BEGIN;
SET LOCAL search_path = pg_catalog, extensions;
DO $$
BEGIN
 IF current_database() <> 'aureka_catalog_ci' OR current_setting('server_version_num')::integer / 10000 <> 18 THEN
  RAISE EXCEPTION 'Disposable PostgreSQL 18 catalog database required';
 END IF;
 IF NOT EXISTS (
  SELECT FROM pg_extension e JOIN pg_namespace n ON n.oid = e.extnamespace
  WHERE e.extname='vector' AND e.extversion='0.8.7' AND n.nspname='extensions'
 ) THEN
  RAISE EXCEPTION 'Expected vector 0.8.7 in extensions, matching the verified Neon baseline';
 END IF;
 IF NOT EXISTS (
  SELECT FROM pg_attribute a WHERE a.attrelid='aureka_system.knowledge_chunks'::regclass
   AND a.attname='embedding' AND a.atttypid='extensions.vector'::regtype AND a.atttypmod=768 AND NOT a.attisdropped
 ) THEN
  RAISE EXCEPTION 'Expected knowledge_chunks.embedding vector(768)';
 END IF;
 IF NOT EXISTS (
  SELECT FROM pg_index i
  JOIN pg_class idx ON idx.oid=i.indexrelid JOIN pg_am am ON am.oid=idx.relam
  JOIN pg_opclass op ON op.oid=i.indclass[0]
  JOIN pg_attribute a ON a.attrelid=i.indrelid AND a.attnum=i.indkey[0]
  WHERE i.indrelid='aureka_system.knowledge_chunks'::regclass
   AND idx.relname='knowledge_chunks_embedding_hnsw' AND am.amname='hnsw'
   AND i.indisvalid AND i.indisready AND i.indnkeyatts=1
   AND op.opcname='vector_cosine_ops' AND a.attname='embedding'
 ) THEN
  RAISE EXCEPTION 'Expected valid cosine HNSW index on knowledge_chunks.embedding';
 END IF;
END $$;

CREATE TEMP TABLE vector_compatibility (
 id integer PRIMARY KEY,
 embedding extensions.vector(768) NOT NULL
) ON COMMIT DROP;
INSERT INTO pg_temp.vector_compatibility(id,embedding) VALUES
 (1, ('[1,0' || repeat(',0',766) || ']')::extensions.vector),
 (2, ('[1,1' || repeat(',0',766) || ']')::extensions.vector),
 (3, ('[0,1' || repeat(',0',766) || ']')::extensions.vector);
CREATE INDEX vector_compatibility_cosine ON pg_temp.vector_compatibility
 USING hnsw(embedding extensions.vector_cosine_ops) WITH (m=16,ef_construction=64);
ANALYZE pg_temp.vector_compatibility;
SET LOCAL enable_seqscan = off;
DO $$
DECLARE anchor extensions.vector := ('[1,0' || repeat(',0',766) || ']')::extensions.vector;
        got integer[];
        query_plan json;
BEGIN
 BEGIN
  INSERT INTO pg_temp.vector_compatibility VALUES(4,'[1,0]'::extensions.vector);
  RAISE EXCEPTION 'Expected two-dimensional insert to be rejected';
 EXCEPTION WHEN data_exception THEN NULL;
 END;
 SELECT array_agg(id ORDER BY distance) INTO got
 FROM (
  SELECT id, embedding <=> anchor AS distance FROM pg_temp.vector_compatibility
  ORDER BY embedding <=> anchor LIMIT 2
 ) nearest;
 IF got IS DISTINCT FROM ARRAY[1,2] THEN
  RAISE EXCEPTION 'Cosine nearest-neighbor ordering mismatch';
 END IF;
 EXPLAIN (FORMAT JSON) SELECT id FROM pg_temp.vector_compatibility ORDER BY embedding <=> anchor LIMIT 2 INTO query_plan;
 IF position('vector_compatibility_cosine' IN query_plan::text)=0 THEN
  RAISE EXCEPTION 'Fixture query did not use its cosine HNSW index';
 END IF;
 IF NOT EXISTS (
  SELECT FROM pg_temp.vector_compatibility
  WHERE id=1 AND extensions.vector_dims(embedding)=768 AND abs(embedding <=> anchor)<1e-8
 ) THEN
  RAISE EXCEPTION 'Vector dimensionality or cosine identity mismatch';
 END IF;
END $$;
ROLLBACK;
