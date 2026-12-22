export interface ResultLink {
  title: Element;
  url: string;
}

/**
 * Finds the links in a page of search results. All four engines mark a result's title as a
 * heading that holds a link or sits inside one, apart from Brave, which uses a titled block.
 */
export function resultLinks(page: ParentNode, from: Pick<Location, 'hostname'>): ResultLink[] {
  const results: ResultLink[] = [];
  for (const title of page.querySelectorAll('h2, h3, a[href] .title, a.result__a')) {
    const link = title.closest('a[href]') ?? title.querySelector('a[href]');
    const url = link ? destination(link.getAttribute('href')!) : null;
    if (url && !isSameEngine(url.hostname, from.hostname)) results.push({ title, url: url.href });
  }
  return results;
}

/** Looks through the redirect addresses some engines wrap around a result. */
export function destination(href: string): URL | null {
  try {
    const url = new URL(href, 'https://search.invalid');
    if (url.hostname === 'search.invalid' && url.pathname !== '/url') return null;
    if (/(^|\.)bing\.com$/.test(url.hostname) && url.pathname.startsWith('/ck/')) {
      const target = url.searchParams.get('u')?.replace(/^a1/, '').replace(/-/g, '+').replace(/_/g, '/');
      return target ? webUrl(atob(target)) : null;
    }
    if (/(^|\.)duckduckgo\.com$/.test(url.hostname) && url.pathname === '/l/') return webUrl(url.searchParams.get('uddg'));
    if (url.pathname === '/url' && (url.hostname === 'search.invalid' || /(^|\.)google\./.test(url.hostname))) {
      return webUrl(url.searchParams.get('q') ?? url.searchParams.get('url'));
    }
    return webUrl(url.href);
  } catch {
    return null;
  }
}

function webUrl(address: string | null): URL | null {
  if (!address) return null;
  const url = new URL(address);
  return url.protocol === 'http:' || url.protocol === 'https:' ? url : null;
}

function isSameEngine(a: string, b: string): boolean {
  const name = (host: string) => host.replace(/^(www|html|search)\./, '');
  return name(a) === name(b);
}
