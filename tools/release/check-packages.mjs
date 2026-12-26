#!/usr/bin/env node
// Checks the structure of the finished packages (VSIX, zip) before anything is
// published (NFR-007): every byte belongs to exactly one entry or the
// directory, local headers and data descriptors agree with the directory, and
// the contents match their checksums. .NET reads only the directory and
// accepts broken packages, so a test with it is not enough; the VS Code Marketplace refused
// 26.3.0 for Linux as "malformed/corrupted" because the last data descriptor
// was overwritten (dotnet/runtime#126344).
//
//   node tools/release/check-packages.mjs <folder with packages, subfolders included>
//
// dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, inflateRawSync } from 'node:zlib';

const [LOCAL, CENTRAL, END, DESCRIPTOR] = [0x04034b50, 0x02014b50, 0x06054b50, 0x08074b50];

/** Problems of a zip archive (no Zip64, no comment); empty if it is sound. */
export function zipProblems(b) {
  const end = b.length - 22;
  if (end < 0 || b.readUInt32LE(end) !== END) return ['no end record at the end of the file'];
  const count = b.readUInt16LE(end + 10);
  const start = b.readUInt32LE(end + 16);
  if (start + b.readUInt32LE(end + 12) !== end) return ['the directory does not end at the end record'];
  const entries = [];
  let at = start;
  for (let i = 0; i < count; i++) {
    if (at + 46 > end || b.readUInt32LE(at) !== CENTRAL) return [`directory entry ${i + 1} of ${count} is damaged`];
    const nameLength = b.readUInt16LE(at + 28);
    entries.push({
      name: b.toString('utf8', at + 46, at + 46 + nameLength),
      flags: b.readUInt16LE(at + 8),
      method: b.readUInt16LE(at + 10),
      crc: b.readUInt32LE(at + 16),
      packed: b.readUInt32LE(at + 20),
      size: b.readUInt32LE(at + 24),
      offset: b.readUInt32LE(at + 42),
    });
    at += 46 + nameLength + b.readUInt16LE(at + 30) + b.readUInt16LE(at + 32);
  }
  if (at !== end) return ['the directory has another length than its entries'];

  const problems = [];
  entries.sort((x, y) => x.offset - y.offset);
  let expected = 0;
  entries.forEach((e, i) => {
    const bad = (text) => problems.push(`${e.name}: ${text}`);
    const next = entries[i + 1]?.offset ?? start;
    if (e.offset !== expected) bad(`starts at ${e.offset} instead of ${expected}`);
    expected = next;
    if (e.offset + 30 > start || b.readUInt32LE(e.offset) !== LOCAL) return bad('no local header');
    const nameLength = b.readUInt16LE(e.offset + 26);
    const data = e.offset + 30 + nameLength + b.readUInt16LE(e.offset + 28);
    if (b.toString('utf8', e.offset + 30, e.offset + 30 + nameLength) !== e.name) bad('other name in the local header');
    if (b.readUInt16LE(e.offset + 6) !== e.flags || b.readUInt16LE(e.offset + 8) !== e.method) bad('other flags or method in the local header');
    const sums = (p) => b.readUInt32LE(p) === e.crc && b.readUInt32LE(p + 4) === e.packed && b.readUInt32LE(p + 8) === e.size;
    let stop = data + e.packed;
    if (e.flags & 8) {
      if (stop + 16 <= next && b.readUInt32LE(stop) === DESCRIPTOR && sums(stop + 4)) stop += 16;
      else if (stop + 12 <= next && sums(stop)) stop += 12;
      else return bad('data descriptor missing or damaged');
    } else if (!sums(e.offset + 14)) bad('other checksum or size in the local header');
    if (stop !== next) return bad(`${next - stop} bytes between its end and the next part`);
    try {
      const packed = b.subarray(data, data + e.packed);
      const content = e.method === 8 ? inflateRawSync(packed) : packed;
      if (content.length !== e.size || crc32(content) !== e.crc) bad('content does not match its checksum');
    } catch (error) {
      bad(error.message);
    }
  });
  return problems;
}

function main([dir]) {
  if (!dir) {
    console.error('usage: check-packages.mjs <folder>');
    process.exit(2);
  }
  const files = fs.readdirSync(dir, { recursive: true }).filter((f) => /\.(vsix|zip)$/.test(f)).sort();
  if (!files.length) {
    console.log(`::error::No packages in ${dir}`);
    process.exit(1);
  }
  for (const f of files) {
    const problems = zipProblems(fs.readFileSync(path.join(dir, f)));
    if (problems.length) process.exitCode = 1;
    console.log(problems.length ? `::error::${f} is damaged: ${problems.slice(0, 5).join('; ')}` : `${f}: ok`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
