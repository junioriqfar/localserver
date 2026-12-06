export function normalizeSiteName(input: string): string {
  const trimmed = input.trim().toLowerCase();
  return trimmed.endsWith(".test") ? trimmed.slice(0, -5) : trimmed;
}

export function isValidSiteName(name: string): boolean {
  return /^[a-z0-9](?:[a-z0-9_-]{0,61}[a-z0-9])?$/.test(name);
}

export function siteDomain(name: string, tld = "test"): string {
  return `${name}.${tld}`;
}
