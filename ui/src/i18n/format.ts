// Locale-aware formatting for code outside React components.
// Inside components, prefer useIntl().formatDate / formatNumber or <FormattedDate>.

export function formatDate(
  locale: string,
  value: Date | number,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium" },
): string {
  return new Intl.DateTimeFormat(locale, options).format(value);
}

export function formatNumber(locale: string, value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(locale, options).format(value);
}
