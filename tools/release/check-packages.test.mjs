// Run: node --test tools/release/check-packages.test.mjs
import assert from 'node:assert/strict';
import test from 'node:test';
import { crc32, deflateRawSync } from 'node:zlib';
import { zipProblems } from './check-packages.mjs';

/** Small zip; `descriptor`: sizes follow the data, as vsce writes files. */
function zip(files) {
  const parts = [];
  const directory = [];
  let offset = 0;
  for (const { name, text, descriptor } of files) {
    const data = deflateRawSync(text);
    const sums = Buffer.alloc(12);
    [crc32(text), data.length, text.length].forEach((v, i) => sums.writeUInt32LE(v, i * 4));
    const common = Buffer.alloc(10); // version, flags, method, time, date
    common.writeUInt16LE(20, 0);
    common.writeUInt16LE(descriptor ? 0x808 : 0x800, 2);
    common.writeUInt16LE(8, 4);
    const names = Buffer.alloc(4);
    names.writeUInt16LE(name.length, 0);
    const local = Buffer.concat([Buffer.from('PK\x03\x04'), common, descriptor ? Buffer.alloc(12) : sums, names, Buffer.from(name), data, ...(descriptor ? [Buffer.from('PK\x07\x08'), sums] : [])]);
    const tail = Buffer.alloc(14); // comment, disk, attributes, offset
    tail.writeUInt32LE(offset, 10);
    directory.push(Buffer.concat([Buffer.from('PK\x01\x02\x14\x00'), common, sums, names, tail, Buffer.from(name)]));
    parts.push(local);
    offset += local.length;
  }
  return withEnd(Buffer.concat(parts), Buffer.concat(directory), files.length);
}

function withEnd(entries, directory, count) {
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06', 'latin1');
  end.writeUInt16LE(count, 8);
  end.writeUInt16LE(count, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(entries.length, 16);
  return Buffer.concat([entries, directory, end]);
}

const files = [
  { name: 'extension.vsixmanifest', text: 'manifest', descriptor: false },
  { name: 'extension/a.js', text: 'a'.repeat(100), descriptor: true },
  { name: 'extension/b.js', text: 'b'.repeat(100), descriptor: true },
];
const start = (b) => b.readUInt32LE(b.length - 6);

test('sound archives, with and without data descriptors', () => {
  assert.deepEqual(zipProblems(zip(files)), []);
  assert.deepEqual(zipProblems(zip(files.slice(0, 1))), []);
});

test('26.3.0: directory written over the last data descriptor', () => {
  const b = zip(files);
  const broken = withEnd(b.subarray(0, start(b) - 16), b.subarray(start(b), b.length - 22), files.length);
  assert.deepEqual(zipProblems(broken), ['extension/b.js: data descriptor missing or damaged']);
});

test('gaps, changed contents and cut files', () => {
  const b = zip(files);
  const gap = withEnd(Buffer.concat([b.subarray(0, start(b)), Buffer.alloc(3)]), b.subarray(start(b), b.length - 22), files.length);
  assert.match(zipProblems(gap).join(), /b\.js: 3 bytes between/);
  const changed = Buffer.from(b);
  changed[30 + files[0].name.length + 2] ^= 0xff;
  assert.equal(zipProblems(changed).length, 1);
  assert.equal(zipProblems(b.subarray(0, b.length - 5)).length, 1);
  assert.equal(zipProblems(Buffer.alloc(0)).length, 1);
});
