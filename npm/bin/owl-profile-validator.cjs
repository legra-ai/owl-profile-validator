#!/usr/bin/env node
'use strict';
try { require('../lib/launcher.cjs').main(); }
catch (error) {
  console.error(`owl-profile-validator: ${error.message}`);
  process.exit(1);
}
