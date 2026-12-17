#!/usr/bin/env node
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const ts = require("typescript");

const HTTP_METHODS = new Set([
  "get",
  "post",
  "put",
  "patch",
  "delete",
  "options",
  "head",
  "trace",
]);

function normalizePath(routePath) {
  return routePath
    .replace(/:([A-Za-z0-9_]+)/g, "{}")
    .replace(/\{[^}/]+\}/g, "{}")
    .replace(/\/+/g, "/")
    .replace(/\/$/, "") || "/";
}

function extractRoutes(sources) {
  const routes = new Set();
  for (const { fileName, content } of sources) {
    const sourceFile = ts.createSourceFile(fileName, content, ts.ScriptTarget.Latest, true);

    function visit(node) {
      if (
        ts.isCallExpression(node) &&
        ts.isPropertyAccessExpression(node.expression) &&
        ts.isIdentifier(node.expression.expression) &&
        ["app", "router"].includes(node.expression.expression.text) &&
        HTTP_METHODS.has(node.expression.name.text.toLowerCase())
      ) {
        const [routeArg] = node.arguments;
        if (routeArg && (ts.isStringLiteral(routeArg) || ts.isNoSubstitutionTemplateLiteral(routeArg))) {
          routes.add(
            `${node.expression.name.text.toUpperCase()} ${normalizePath(routeArg.text)}`,
          );
        }
      }
      ts.forEachChild(node, visit);
    }

    visit(sourceFile);
  }
  return routes;
}

function parseOpenApiRoutes(spec) {
  const routes = new Set();
  let insidePaths = false;
  let currentPath = null;
  let currentOperation = null;
  for (const line of spec.split(/\r?\n/)) {
    if (!insidePaths) {
      if (/^paths:\s*$/.test(line)) insidePaths = true;
      continue;
    }
    if (/^\S/.test(line)) break;

    const pathMatch = line.match(/^ {2}(\/[^:]*):\s*$/);
    if (pathMatch) {
      currentPath = normalizePath(pathMatch[1]);
      currentOperation = null;
      continue;
    }

    const methodMatch = line.match(/^ {4}(get|post|put|patch|delete|options|head|trace):\s*$/i);
    if (methodMatch && currentPath) {
      currentOperation = `${methodMatch[1].toUpperCase()} ${currentPath}`;
      routes.add(currentOperation);
      continue;
    }

    if (/^ {6}x-indexer:\s*false\s*$/.test(line) && currentOperation) {
      routes.delete(currentOperation);
    }
  }
  return routes;
}

function compareRoutes(registered, documented) {
  return {
    missingFromSpec: [...registered].filter((route) => !documented.has(route)).sort(),
    noLongerRegistered: [...documented].filter((route) => !registered.has(route)).sort(),
  };
}

if (require.main === module) {
  const indexerRoot = path.resolve(__dirname, "..");
  const sourceFiles = [
    path.join(indexerRoot, "src/server.ts"),
    path.join(indexerRoot, "src/webhooks/routes.ts"),
  ];
  const projectRoot = path.resolve(indexerRoot, "..");
  const specPath = process.argv[2]
    ? path.resolve(projectRoot, process.argv[2])
    : path.join(projectRoot, "docs/openapi.yaml");
  const registered = extractRoutes(
    sourceFiles.map((fileName) => ({ fileName, content: fs.readFileSync(fileName, "utf8") })),
  );
  const result = compareRoutes(registered, parseOpenApiRoutes(fs.readFileSync(specPath, "utf8")));
  const hasDifferences =
    result.missingFromSpec.length > 0 || result.noLongerRegistered.length > 0;

  if (hasDifferences) {
    console.error("OpenAPI route parity check failed:");
    if (result.missingFromSpec.length > 0) {
      console.error("Registered routes missing from docs/openapi.yaml:");
      for (const route of result.missingFromSpec) console.error(`  - ${route}`);
    }
    if (result.noLongerRegistered.length > 0) {
      console.error("Documented routes no longer registered:");
      for (const route of result.noLongerRegistered) console.error(`  - ${route}`);
    }
    process.exitCode = 1;
  } else {
    console.log(`OpenAPI route parity verified (${registered.size} route/method pairs).`);
  }
}

module.exports = {
  compareRoutes,
  extractRoutes,
  normalizePath,
  parseOpenApiRoutes,
};
