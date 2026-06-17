#!/usr/bin/env bun
/**
 * Model Catalog Validator
 * Validates all catalog JSON files against the schema
 */

import { readdir, readFile } from 'fs/promises';
import { join } from 'path';
import Ajv from 'ajv';
import addFormats from 'ajv-formats';

const CATALOG_DIR = join(import.meta.dir, '..', 'catalogs');
const SCHEMA_PATH = join(import.meta.dir, '..', 'schema', 'catalog.schema.json');

interface ValidationResult {
  file: string;
  valid: boolean;
  errors?: string[];
  modelCount?: number;
  hiddenCount?: number;
}

async function validateCatalogs(): Promise<void> {
  console.log('Model Catalog Validator');
  console.log('='.repeat(50));

  // Load schema
  const schemaText = await readFile(SCHEMA_PATH, 'utf-8');
  const schema = JSON.parse(schemaText);

  // Setup validator
  const ajv = new Ajv({ allErrors: true });
  addFormats(ajv);
  const validate = ajv.compile(schema);

  // Find catalog files
  const files = await readdir(CATALOG_DIR);
  const jsonFiles = files.filter(f => f.endsWith('.json'));

  if (jsonFiles.length === 0) {
    console.log('No catalog files found in', CATALOG_DIR);
    process.exit(1);
  }

  const results: ValidationResult[] = [];

  for (const file of jsonFiles) {
    const filePath = join(CATALOG_DIR, file);
    const content = await readFile(filePath, 'utf-8');

    try {
      const catalog = JSON.parse(content);
      const valid = validate(catalog);

      const result: ValidationResult = {
        file,
        valid: !!valid,
        modelCount: catalog.models?.length || 0,
        hiddenCount: catalog.models?.filter((m: any) => m.hidden === true).length || 0,
      };

      if (!valid && validate.errors) {
        result.errors = validate.errors.map(e =>
          `${e.instancePath || '/'}: ${e.message}`
        );
      }

      results.push(result);
    } catch (e) {
      results.push({
        file,
        valid: false,
        errors: [`JSON parse error: ${e}`]
      });
    }
  }

  // Print results
  let allValid = true;

  for (const r of results) {
    console.log(`\n${r.file}:`);
    if (r.valid) {
      console.log(`  VALID - ${r.modelCount} models (${r.hiddenCount} permanently hidden)`);
    } else {
      allValid = false;
      console.log('  INVALID');
      r.errors?.forEach(e => console.log(`    - ${e}`));
    }
  }

  console.log('\n' + '='.repeat(50));

  if (allValid) {
    console.log('All catalogs valid');
    process.exit(0);
  } else {
    console.log('Validation failed');
    process.exit(1);
  }
}

validateCatalogs().catch(e => {
  console.error('Validator error:', e);
  process.exit(1);
});
