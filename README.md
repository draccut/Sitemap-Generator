# Sitemap Generator

## Project rationale

Sitemaps with last-modification timestamps help Google crawl only data the search engine does not already know. That raises the chance that new content is indexed.

If URLs are crawled again when nothing changed, those requests use budget that could go to new content. A precise `lastmod` field reduces unnecessary crawls and improves efficiency for both the crawler and your own server.

----

## Three kinds of URL / file mapping

Configuration is done in the XML file `sitemap_config.xml`. There are three mechanisms for how URLs enter the sitemap:

### 1. Static links (`static_links`)

Fixed URLs defined directly in the configuration. Each entry has a `url` and an `interval` value.

| Value | Meaning |
|------|-----------|
| `TODAY` | Start of today (00:00:00 local) |
| *empty* | Fallback default date from `DEFAULT_LASTMOD` in `sitemap_builder.rs` |
| Timestamp | Fixed time in the format `%Y-%m-%dT%H:%M:%S%:z` |

Invalid intervals are skipped with an error message and do not appear in the sitemap.

### 2. Dynamic links (`dynamic_links`)

Paths with a `{}` placeholder replaced by a consecutive number. The number range (`nr_from`  . . .  `nr_to`) comes from the XML configuration.

For each generated file:

- The **file contents** are used as the sitemap URL (`loc`).
- The file s **last modification time** (mtime) is used as `lastmod`.

Store paths simply in files with numbered names.

### 3. Recursive directories (`recursiv_dir`)

A filesystem path is walked recursively. Each found file is mapped to a URL under the configured `base_domain`.

Example:

| Field | Value |
|------|------|
| `path` | `/var/www/html/index_folder` |
| `base_domain` | `https://example.com/index_folder` |

A file `/var/www/html/index_folder/docs/guide.html` becomes  
`https://example.com/index_folder/docs/guide.html`.  
`lastmod` again comes from the file s mtime.

This way you can index a whole frontend or backend directory without configuring single entries.

----

## Sitemap crawler (`sitemap_crawler`)

If you want to crawl the frontend by URL and generate entries based on this map:
```
cd sitemap_crawler
cargo build --release
target/release/sitemap_crawler https://ixxc.de -o sitemap.xml
```

----

## Architecture

The service uses **two threads**:

1. **Builder thread (async)**
   Reads the XML config, file metadata, URL files, and, only if configured, the crawled external sitemap(s). From that it builds the full sitemap. The result is kept on the **heap** in a **read-only buffer** that the server thread only reads. That avoids locks and race conditions when serving the sitemap.

2. **Server thread**
   Serves the read-only buffer over HTTP. TLS is handled by a reverse proxy in front (e.g. nginx, Caddy, Apache). The sitemap service itself speaks plain HTTP only.

### Privileges & isolation

If the process is started as **root**, it automatically creates a system user and group `sitemap`. Both the server and the builder thread then switch to that unprivileged context. Config reading, filesystem walks, optional sitemap crawling, and HTTP serving therefore run without root rights.

