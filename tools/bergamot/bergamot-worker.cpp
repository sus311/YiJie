// bergamot-worker: drop-in replacement for translation-runtime/worker.py.
//
// Protocol (identical to worker.py, one JSON object per line):
//   request : {"rows": [["sentence", "sentence"], ["sentence"]], "source": "en"|"zh"}
//   response: {"translation": "line1\nline2"}  or  {"error": "message"}
//
// The two models are passed on the command line so no directory layout is assumed:
//   bergamot-worker <en-zh config.yml> <zh-en config.yml>

#include "translator/parser.h"
#include "translator/response.h"
#include "translator/response_options.h"
#include "translator/service.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <future>
#include <map>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#endif

#include <sstream>

namespace {

void putUtf8(std::string &out, unsigned cp) {
  if (cp < 0x80) {
    out += static_cast<char>(cp);
  } else if (cp < 0x800) {
    out += static_cast<char>(0xC0 | (cp >> 6));
    out += static_cast<char>(0x80 | (cp & 0x3F));
  } else if (cp < 0x10000) {
    out += static_cast<char>(0xE0 | (cp >> 12));
    out += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
    out += static_cast<char>(0x80 | (cp & 0x3F));
  } else {
    out += static_cast<char>(0xF0 | (cp >> 18));
    out += static_cast<char>(0x80 | ((cp >> 12) & 0x3F));
    out += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
    out += static_cast<char>(0x80 | (cp & 0x3F));
  }
}

int hex4(const char *p) {
  int v = 0;
  for (int i = 0; i < 4; ++i) {
    char c = p[i];
    v <<= 4;
    if (c >= '0' && c <= '9') v |= c - '0';
    else if (c >= 'a' && c <= 'f') v |= c - 'a' + 10;
    else if (c >= 'A' && c <= 'F') v |= c - 'A' + 10;
    else return -1;
  }
  return v;
}

// Decode a JSON string literal starting at the opening quote. Returns the index
// just past the closing quote.
size_t parseString(const std::string &s, size_t p, std::string &out) {
  if (p >= s.size() || s[p] != '"') return p;
  ++p;
  while (p < s.size()) {
    char c = s[p];
    if (c == '"') return p + 1;
    if (c == '\\' && p + 1 < s.size()) {
      char e = s[p + 1];
      p += 2;
      switch (e) {
        case 'n': out += '\n'; break;
        case 't': out += '\t'; break;
        case 'r': out += '\r'; break;
        case 'b': out += '\b'; break;
        case 'f': out += '\f'; break;
        case '/': out += '/'; break;
        case '\\': out += '\\'; break;
        case '"': out += '"'; break;
        case 'u':
          if (p + 4 <= s.size()) {
            int cp = hex4(s.data() + p);
            p += 4;
            if (cp >= 0xD800 && cp <= 0xDBFF && p + 6 <= s.size() && s[p] == '\\' &&
                s[p + 1] == 'u') {
              int lo = hex4(s.data() + p + 2);
              if (lo >= 0xDC00 && lo <= 0xDFFF) {
                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                p += 6;
              }
            }
            if (cp > 0) putUtf8(out, static_cast<unsigned>(cp));
          }
          break;
        default: out += e; break;
      }
      continue;
    }
    out += c;
    ++p;
  }
  return p;
}

bool parseRows(const std::string &s, std::vector<std::vector<std::string>> &rows) {
  size_t k = s.find("\"rows\"");
  if (k == std::string::npos) return false;
  size_t p = s.find('[', k);
  if (p == std::string::npos) return false;
  ++p;
  while (p < s.size()) {
    char c = s[p];
    if (c == ']') return true;  // end of the outer array
    if (c == '[') {
      rows.emplace_back();
      ++p;
      while (p < s.size()) {
        char d = s[p];
        if (d == ']') { ++p; break; }
        if (d == '"') {
          std::string item;
          p = parseString(s, p, item);
          rows.back().push_back(item);
          continue;
        }
        ++p;
      }
      continue;
    }
    ++p;
  }
  return true;
}

std::string parseSource(const std::string &s) {
  size_t k = s.find("\"source\"");
  if (k == std::string::npos) return std::string();
  size_t colon = s.find(':', k);
  if (colon == std::string::npos) return std::string();
  size_t q = s.find('"', colon);
  if (q == std::string::npos) return std::string();
  std::string v;
  parseString(s, q, v);
  return v;
}

void appendEscaped(std::string &out, const std::string &s) {
  for (size_t i = 0; i < s.size(); ++i) {
    unsigned char c = static_cast<unsigned char>(s[i]);
    switch (c) {
      case '"': out += "\\\""; break;
      case '\\': out += "\\\\"; break;
      case '\n': out += "\\n"; break;
      case '\r': out += "\\r"; break;
      case '\t': out += "\\t"; break;
      default:
        if (c < 0x20) {
          char buf[8];
          std::snprintf(buf, sizeof(buf), "\\u%04x", c);
          out += buf;
        } else {
          out += static_cast<char>(c);
        }
    }
  }
}

// English apostrophes are normalized the way worker.py does it for en-zh.
std::string prepareSentence(const std::string &s, const std::string &pair) {
  if (pair != "en-zh") return s;
  std::string t = s;
  for (size_t i = 0; i < t.size(); ++i)
    if (t[i] == '\'') {
      t[i] = static_cast<char>(0xE2);
      t.insert(i + 1, "\x80\x99");
      i += 2;
    }
  return t;
}

// Tauri hands us a Win32 extended path (\\?\D:\...) and we append our own
// separators to it. Extended paths reject forward slashes and reject being
// reinterpreted, so strip the prefix and let the ordinary rules apply: the
// models directory is nowhere near MAX_PATH.
std::string stripExtendedPrefix(std::string path) {
  if (path.size() >= 8 && path.compare(0, 8, "\\\\?\\UNC\\") == 0)
    return "\\\\" + path.substr(8);
  if (path.size() >= 4 && path.compare(0, 4, "\\\\?\\") == 0)
    return path.substr(4);
  return path;
}

// MSVC resolves narrow paths through the ANSI code page, so ifstream cannot open
// a UTF-8 path that contains non-ASCII characters. Read the bytes through the
// wide API and let parseOptionsFromString do the YAML work.
std::string readUtf8Text(const std::string &path) {
#ifdef _WIN32
  int needed = MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, nullptr, 0);
  std::wstring widePath(needed > 0 ? static_cast<size_t>(needed) : 0, L'\0');
  if (needed > 0) MultiByteToWideChar(CP_UTF8, 0, path.c_str(), -1, &widePath[0], needed);
  FILE *file = widePath.empty() ? nullptr : _wfopen(widePath.c_str(), L"rb");
  if (!file) throw std::runtime_error("could not read " + path);
  std::string text;
  char buffer[65536];
  size_t got = 0;
  while ((got = fread(buffer, 1, sizeof(buffer), file)) > 0) text.append(buffer, got);
  fclose(file);
  return text;
#else
  std::ifstream in(path, std::ios::binary);
  if (!in) throw std::runtime_error("could not read " + path);
  std::stringstream buffer;
  buffer << in.rdbuf();
  return buffer.str();
#endif
}

}  // namespace

#ifdef _WIN32
int wmain(int argc, wchar_t **wargv) {
#else
int main(int argc, char **argv) {
#endif
  using namespace marian::bergamot;

  // On Windows the CRT converts the command line through the ANSI code page,
  // which destroys non-ASCII paths before main() ever sees them. wmain gives us
  // the wide form, so convert back to UTF-8 once and use that everywhere.
  std::vector<std::string> args;
#ifdef _WIN32
  for (int i = 0; i < argc; ++i) {
    int need = WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, nullptr, 0, nullptr, nullptr);
    std::string converted(need > 1 ? static_cast<size_t>(need - 1) : 0, '\0');
    if (need > 1) WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, &converted[0], need, nullptr, nullptr);
    args.push_back(converted);
  }
#else
  for (int i = 0; i < argc; ++i) args.push_back(argv[i]);
#endif

  // Two calling conventions are supported.
  //   1. bergamot-worker <en-zh config.yml> <zh-en config.yml>
  //   2. python.exe -I -B -X utf8 -u worker.py <models dir>
  //      The second is how the desktop app starts its engine; options, the
  //      worker.py shim and anything else non-positional are skipped, and the
  //      remaining directory is expected to hold en-zh/ and zh-en/ subfolders.
  std::vector<std::string> positional;
  for (int i = 1; i < argc; ++i) {
    std::string a = args[i];
    if (!a.empty() && a[0] == '-') continue;
    if (a.size() >= 9 && a.compare(a.size() - 9, 9, "worker.py") == 0) continue;
    positional.push_back(stripExtendedPrefix(a));
  }

  auto isYaml = [](const std::string &p) {
    return p.size() > 4 && (p.compare(p.size() - 4, 4, ".yml") == 0 ||
                            p.compare(p.size() - 5, 5, ".yaml") == 0);
  };

  std::string enZhConfig;
  std::string zhEnConfig;
  if (positional.size() >= 2 && isYaml(positional[0]) && isYaml(positional[1])) {
    enZhConfig = positional[0];
    zhEnConfig = positional[1];
  } else if (!positional.empty()) {
    std::string root = stripExtendedPrefix(positional.back());
    while (root.size() > 1 && (root.back() == '\\' || root.back() == '/'))
      root.pop_back();
#ifdef _WIN32
    const char separatorChar = '\\';
#else
    const char separatorChar = '/';
#endif
    enZhConfig = root + separatorChar + "en-zh" + separatorChar +
                 "config.intgemm8bitalpha.yml";
    zhEnConfig = root + separatorChar + "zh-en" + separatorChar +
                 "config.intgemm8bitalpha.yml";
  } else {
    std::fprintf(stderr,
                 "usage: %s <en-zh config.yml> <zh-en config.yml>\n"
                 "       %s <models dir>\n",
                 args[0].c_str(), args[0].c_str());
    return 2;
  }

#ifdef _WIN32
  _setmode(_fileno(stdin), _O_BINARY);
  _setmode(_fileno(stdout), _O_BINARY);
#endif

  const std::string configPaths[2] = {enZhConfig, zhEnConfig};
  const char *configs[2] = {configPaths[0].c_str(), configPaths[1].c_str()};

  AsyncService::Config config;
  AsyncService service(config);

  std::map<std::string, std::shared_ptr<TranslationModel>> models;
  // The app alternates between directions. The old Python worker dropped the
  // other direction's engine on every switch and Argos therefore never held two
  // models, so keep at most one alive here as well.
  std::string loadedPair;

  std::string line;
  while (std::getline(std::cin, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    if (line.empty()) continue;

    std::string response;
    try {
      std::vector<std::vector<std::string>> rows;
      if (!parseRows(line, rows)) throw std::runtime_error("missing rows");

      const std::string source = parseSource(line);
      const std::string pair = (source == "zh") ? "zh-en" : "en-zh";
      const std::string separator = (pair == "en-zh") ? "" : " ";

      if (!loadedPair.empty() && loadedPair != pair) {
        // AggregateBatchingPool inserts every model it has seen into its own
        // queue and only erases it once that model reports an empty batch, so
        // dropping our shared_ptr alone leaves the other direction's model
        // alive. Clear the pool first, then our map.
        service.clear();
        models.clear();
      }
      loadedPair = pair;

      auto it = models.find(pair);
      if (it == models.end()) {
        const std::string configPath = (pair == "en-zh") ? configs[0] : configs[1];
        std::string cfgText = readUtf8Text(configPath);
        auto options = parseOptionsFromString(cfgText, true, configPath);
        auto model = service.createCompatibleModel(options);
        it = models.emplace(pair, model).first;
      }
      auto model = it->second;

      std::vector<std::string> inputs;
      inputs.reserve(rows.size());
      for (size_t r = 0; r < rows.size(); ++r) {
        std::string joined;
        for (size_t i = 0; i < rows[r].size(); ++i) {
          if (i) joined += separator;
          joined += prepareSentence(rows[r][i], pair);
        }
        inputs.push_back(joined);
      }

      std::string translation;
      for (size_t r = 0; r < inputs.size(); ++r) {
        if (r) translation += '\n';
        std::promise<Response> promise;
        auto future = promise.get_future();
        ResponseOptions responseOptions;
        service.translate(
            model, std::move(inputs[r]),
            [&promise](Response &&response) { promise.set_value(std::move(response)); },
            responseOptions);
        Response response = future.get();
        translation += response.target.text;
      }

      response = "{\"translation\":\"";
      appendEscaped(response, translation);
      response += "\"}";
    } catch (const std::exception &error) {
      response = "{\"error\":\"";
      appendEscaped(response, error.what());
      response += "\"}";
    }

    std::fwrite(response.data(), 1, response.size(), stdout);
    std::fputc('\n', stdout);
    std::fflush(stdout);
  }

  return 0;
}
