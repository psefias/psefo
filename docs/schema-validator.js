/**
 * Pure-JavaScript JSON Schema Draft 2020-12 validator for Psefo schemas
 * (psefo-1.schema.json & psefo-check-1.schema.json).
 * Zero external dependencies. Works offline, in browser, and in Node.js.
 */
(function (root) {
  'use strict';

  function decodePointerSegment(seg) {
    return seg.replace(/~1/g, '/').replace(/~0/g, '~');
  }

  function resolveRef(rootSchema, ref) {
    if (ref === '#') return rootSchema;
    if (!ref || !ref.startsWith('#/')) {
      throw new Error('Unsupported external $ref: ' + ref);
    }
    const parts = ref.slice(2).split('/').map(decodePointerSegment);
    let cur = rootSchema;
    for (let i = 0; i < parts.length; i++) {
      if (cur && typeof cur === 'object' && Object.prototype.hasOwnProperty.call(cur, parts[i])) {
        cur = cur[parts[i]];
      } else {
        throw new Error('Unresolvable $ref: ' + ref);
      }
    }
    return cur;
  }

  function deepEqual(a, b) {
    if (a === b) return true;
    if (a === null || b === null || typeof a !== typeof b) return false;
    if (Array.isArray(a)) {
      if (!Array.isArray(b) || a.length !== b.length) return false;
      for (let i = 0; i < a.length; i++) {
        if (!deepEqual(a[i], b[i])) return false;
      }
      return true;
    }
    if (typeof a === 'object') {
      if (Array.isArray(b)) return false;
      const ka = Object.keys(a);
      const kb = Object.keys(b);
      if (ka.length !== kb.length) return false;
      for (let i = 0; i < ka.length; i++) {
        const k = ka[i];
        if (!Object.prototype.hasOwnProperty.call(b, k) || !deepEqual(a[k], b[k])) return false;
      }
      return true;
    }
    return false;
  }

  function jsonType(val) {
    if (val === null) return 'null';
    if (Array.isArray(val)) return 'array';
    if (typeof val === 'number') return Number.isInteger(val) ? 'integer' : 'number';
    return typeof val;
  }

  function matchesType(val, expected) {
    if (Array.isArray(expected)) {
      return expected.some(function (t) { return matchesType(val, t); });
    }
    const actual = jsonType(val);
    if (expected === 'number') return actual === 'number' || actual === 'integer';
    return actual === expected;
  }

  function checkFormat(val, fmt) {
    if (typeof val === 'number') {
      if (fmt === 'uint8') return Number.isInteger(val) && val >= 0 && val <= 255;
      if (fmt === 'uint16') return Number.isInteger(val) && val >= 0 && val <= 65535;
      if (fmt === 'uint32' || fmt === 'uint') return Number.isInteger(val) && val >= 0 && val <= 4294967295;
      if (fmt === 'uint64') return Number.isInteger(val) && val >= 0;
      if (fmt === 'int64' || fmt === 'int32') return Number.isInteger(val);
    }
    if (typeof val === 'string') {
      if (fmt === 'date-time') return !isNaN(Date.parse(val));
      if (fmt === 'date') return /^\d{4}-\d{2}-\d{2}$/.test(val);
    }
    return true;
  }

  function fmtPath(path) {
    return path || '#';
  }

  function escapePtr(key) {
    return String(key).replace(/~/g, '~0').replace(/\//g, '~1');
  }

  function validateNode(value, schema, rootSchema, path, errors, depth) {
    if (depth > 80) {
      errors.push({ path: fmtPath(path), keyword: 'depth', message: 'Maximum schema recursion depth exceeded.' });
      return;
    }
    if (typeof schema === 'boolean') {
      if (!schema) {
        errors.push({ path: fmtPath(path), keyword: 'false', message: 'Value is disallowed by boolean schema (false).' });
      }
      return;
    }
    if (!schema || typeof schema !== 'object') return;

    // Resolve $ref (Draft 2020-12 allows sibling keywords alongside $ref)
    if (typeof schema.$ref === 'string') {
      let target;
      try {
        target = resolveRef(rootSchema, schema.$ref);
      } catch (err) {
        errors.push({ path: fmtPath(path), keyword: '$ref', message: err.message });
        return;
      }
      validateNode(value, target, rootSchema, path, errors, depth + 1);
    }

    // type
    if (schema.type !== undefined) {
      if (!matchesType(value, schema.type)) {
        const exp = Array.isArray(schema.type) ? schema.type.join(' | ') : schema.type;
        errors.push({
          path: fmtPath(path),
          keyword: 'type',
          message: 'Expected type ' + exp + ', got ' + jsonType(value) + '.'
        });
        return;
      }
    }

    // const
    if (Object.prototype.hasOwnProperty.call(schema, 'const')) {
      if (!deepEqual(value, schema.const)) {
        errors.push({
          path: fmtPath(path),
          keyword: 'const',
          message: 'Expected exact constant ' + JSON.stringify(schema.const) + ', got ' + JSON.stringify(value) + '.'
        });
      }
    }

    // enum
    if (Array.isArray(schema.enum)) {
      const ok = schema.enum.some(function (item) { return deepEqual(value, item); });
      if (!ok) {
        errors.push({
          path: fmtPath(path),
          keyword: 'enum',
          message: 'Value ' + JSON.stringify(value) + ' is not in allowed enum [' + schema.enum.map(JSON.stringify).join(', ') + '].'
        });
      }
    }

    // numeric bounds
    if (typeof value === 'number') {
      if (typeof schema.minimum === 'number' && value < schema.minimum) {
        errors.push({ path: fmtPath(path), keyword: 'minimum', message: 'Value ' + value + ' is below minimum ' + schema.minimum + '.' });
      }
      if (typeof schema.maximum === 'number' && value > schema.maximum) {
        errors.push({ path: fmtPath(path), keyword: 'maximum', message: 'Value ' + value + ' exceeds maximum ' + schema.maximum + '.' });
      }
    }

    // string constraints
    if (typeof value === 'string') {
      if (typeof schema.minLength === 'number' && value.length < schema.minLength) {
        errors.push({ path: fmtPath(path), keyword: 'minLength', message: 'String length ' + value.length + ' is shorter than minLength ' + schema.minLength + '.' });
      }
      if (typeof schema.maxLength === 'number' && value.length > schema.maxLength) {
        errors.push({ path: fmtPath(path), keyword: 'maxLength', message: 'String length ' + value.length + ' exceeds maxLength ' + schema.maxLength + '.' });
      }
      if (typeof schema.pattern === 'string') {
        const re = new RegExp(schema.pattern);
        if (!re.test(value)) {
          errors.push({ path: fmtPath(path), keyword: 'pattern', message: 'String does not match pattern /' + schema.pattern + '/.' });
        }
      }
    }

    // format
    if (typeof schema.format === 'string') {
      if (!checkFormat(value, schema.format)) {
        errors.push({ path: fmtPath(path), keyword: 'format', message: 'Value does not satisfy format "' + schema.format + '".' });
      }
    }

    // array constraints
    if (Array.isArray(value)) {
      if (typeof schema.minItems === 'number' && value.length < schema.minItems) {
        errors.push({ path: fmtPath(path), keyword: 'minItems', message: 'Array has ' + value.length + ' items; minimum is ' + schema.minItems + '.' });
      }
      if (typeof schema.maxItems === 'number' && value.length > schema.maxItems) {
        errors.push({ path: fmtPath(path), keyword: 'maxItems', message: 'Array has ' + value.length + ' items; maximum is ' + schema.maxItems + '.' });
      }
      let startIdx = 0;
      if (Array.isArray(schema.prefixItems)) {
        for (let i = 0; i < schema.prefixItems.length && i < value.length; i++) {
          validateNode(value[i], schema.prefixItems[i], rootSchema, path + '/' + i, errors, depth + 1);
        }
        startIdx = schema.prefixItems.length;
      }
      if (schema.items !== undefined) {
        for (let i = startIdx; i < value.length; i++) {
          validateNode(value[i], schema.items, rootSchema, path + '/' + i, errors, depth + 1);
        }
      }
    }

    // object constraints
    if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
      if (Array.isArray(schema.required)) {
        for (let i = 0; i < schema.required.length; i++) {
          const req = schema.required[i];
          if (!Object.prototype.hasOwnProperty.call(value, req)) {
            errors.push({
              path: fmtPath(path),
              keyword: 'required',
              message: 'Missing required property "' + req + '".'
            });
          }
        }
      }

      const props = (schema.properties && typeof schema.properties === 'object') ? schema.properties : null;
      const keys = Object.keys(value);
      for (let i = 0; i < keys.length; i++) {
        const k = keys[i];
        const childPath = path + '/' + escapePtr(k);
        if (props && Object.prototype.hasOwnProperty.call(props, k)) {
          validateNode(value[k], props[k], rootSchema, childPath, errors, depth + 1);
        } else if (schema.additionalProperties !== undefined) {
          if (schema.additionalProperties === false) {
            errors.push({
              path: fmtPath(childPath),
              keyword: 'additionalProperties',
              message: 'Unexpected additional property "' + k + '".'
            });
          } else if (typeof schema.additionalProperties === 'object') {
            validateNode(value[k], schema.additionalProperties, rootSchema, childPath, errors, depth + 1);
          }
        }
      }
    }

    // allOf
    if (Array.isArray(schema.allOf)) {
      for (let i = 0; i < schema.allOf.length; i++) {
        validateNode(value, schema.allOf[i], rootSchema, path, errors, depth + 1);
      }
    }

    // anyOf
    if (Array.isArray(schema.anyOf)) {
      let matched = false;
      let bestErrs = null;
      for (let i = 0; i < schema.anyOf.length; i++) {
        const subErrs = [];
        validateNode(value, schema.anyOf[i], rootSchema, path, subErrs, depth + 1);
        if (subErrs.length === 0) {
          matched = true;
          break;
        }
        if (!bestErrs || subErrs.length < bestErrs.length) bestErrs = subErrs;
      }
      if (!matched) {
        const detail = bestErrs && bestErrs[0] ? ' Closest branch: ' + bestErrs[0].path + ' — ' + bestErrs[0].message : '';
        errors.push({
          path: fmtPath(path),
          keyword: 'anyOf',
          message: 'Value did not match any allowed branch in anyOf (' + schema.anyOf.length + ' variants).' + detail
        });
      }
    }

    // oneOf
    if (Array.isArray(schema.oneOf)) {
      let matches = 0;
      let bestErrs = null;
      for (let i = 0; i < schema.oneOf.length; i++) {
        const subErrs = [];
        validateNode(value, schema.oneOf[i], rootSchema, path, subErrs, depth + 1);
        if (subErrs.length === 0) {
          matches++;
        } else if (!bestErrs || subErrs.length < bestErrs.length) {
          bestErrs = subErrs;
        }
      }
      if (matches !== 1) {
        const detail = matches === 0 && bestErrs && bestErrs[0]
          ? ' Closest variant: ' + bestErrs[0].path + ' — ' + bestErrs[0].message
          : '';
        errors.push({
          path: fmtPath(path),
          keyword: 'oneOf',
          message: matches === 0
            ? 'Value matched 0 of ' + schema.oneOf.length + ' oneOf variants.' + detail
            : 'Value ambiguously matched ' + matches + ' oneOf variants (expected exactly 1).'
        });
      }
    }

    // not
    if (schema.not !== undefined) {
      const subErrs = [];
      validateNode(value, schema.not, rootSchema, path, subErrs, depth + 1);
      if (subErrs.length === 0) {
        errors.push({ path: fmtPath(path), keyword: 'not', message: 'Value must not match the "not" subschema.' });
      }
    }
  }

  function validate(data, schema) {
    const t0 = (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now();
    const errors = [];
    validateNode(data, schema, schema, '#', errors, 0);
    const t1 = (typeof performance !== 'undefined' && performance.now) ? performance.now() : Date.now();
    return {
      valid: errors.length === 0,
      errors: errors,
      durationMs: Math.max(0.01, +(t1 - t0).toFixed(2))
    };
  }

  const api = { validate: validate, resolveRef: resolveRef };
  if (typeof module !== 'undefined' && module.exports) {
    module.exports = api;
  } else {
    root.PsefoSchemaValidator = api;
  }
})(typeof window !== 'undefined' ? window : globalThis);
