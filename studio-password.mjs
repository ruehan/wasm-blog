import { randomBytes, scrypt, timingSafeEqual } from "node:crypto";
import { promisify } from "node:util";

const derive = promisify(scrypt);
const options = { N: 32768, r: 8, p: 3, maxmem: 64 * 1024 * 1024 };
const format = /^scrypt-v1:([\w-]{22}):([\w-]{43})$/;

export function validCredential(value) {
  return (
    typeof value === "string" &&
    (/^[\w-]{43,128}$/.test(value) || format.test(value))
  );
}

export async function passwordRecord(password) {
  if (
    password.length < 15 ||
    password.length > 128 ||
    password !== password.trim() ||
    /[\r\n]/.test(password)
  )
    throw new Error(
      "Use a single password of 15–128 characters without outer whitespace.",
    );
  const salt = randomBytes(16);
  const digest = await derive(password, salt, 32, options);
  return (
    "scrypt-v1:" +
    salt.toString("base64url") +
    ":" +
    digest.toString("base64url")
  );
}

export async function matchesCredential(key, input) {
  const record = format.exec(key.toString());
  if (!record)
    return input.length === key.length && timingSafeEqual(input, key);
  const actual = await derive(
    input,
    Buffer.from(record[1], "base64url"),
    32,
    options,
  );
  return timingSafeEqual(actual, Buffer.from(record[2], "base64url"));
}
