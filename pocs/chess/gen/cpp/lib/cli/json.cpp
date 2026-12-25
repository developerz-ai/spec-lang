// The `cli` library's runtime for C++ (libs/cli/real/cpp): a strict JSON reader for the store.
#include "lib/cli/json.hpp"

#include <algorithm>
#include <set>

#include "rt/halt.hpp"
#include "rt/text.hpp"

namespace lib::cli {

namespace {

// How many arrays and objects may stand one in another. It bounds the reader's recursion, so the writer keeps to it.
constexpr int kMaxDepth = 64;

// In an object of so few members a name is looked for among them.
constexpr std::size_t kFew = 16;

struct Malformed {
  Problem why = Problem::syntax;
};

class Reader {
 public:
  explicit Reader(std::string_view text) : text_(text) {}

  Json document() {
    space();
    Json value = this->value(0);
    space();
    if (at_ != text_.size()) throw Malformed{};
    return value;
  }

 private:
  char peek() const {
    return at_ < text_.size() ? text_[at_] : '\0';
  }
  bool done() const {
    return at_ >= text_.size();
  }

  void space() {
    while (!done() && (peek() == ' ' || peek() == '\t' || peek() == '\n' || peek() == '\r')) ++at_;
  }

  void expect(char c) {
    if (done() || peek() != c) throw Malformed{};
    ++at_;
  }

  void word(std::string_view w) {
    if (!text_.substr(at_).starts_with(w)) throw Malformed{};
    at_ += w.size();
  }

  Json value(int depth) {
    if (depth > kMaxDepth) throw Malformed{Problem::deep};
    if (done()) throw Malformed{};
    switch (peek()) {
      case '{':
        return object(depth);
      case '[':
        return array(depth);
      case '"': {
        Json j = Json::of(Json::Kind::String);
        j.string = string();
        return j;
      }
      case 't':
        word("true");
        return boolean(true);
      case 'f':
        word("false");
        return boolean(false);
      case 'n':
        word("null");
        return Json{};
      default:
        return number();
    }
  }

  static Json boolean(bool value) {
    Json j = Json::of(Json::Kind::Bool);
    j.boolean = value;
    return j;
  }

  Json object(int depth) {
    expect('{');
    Json j = Json::of(Json::Kind::Object);
    space();
    if (peek() == '}') {
      ++at_;
      return j;
    }
    // Of more: to look through all of them for each would take the square of their number.
    std::set<std::string> names;
    for (;;) {
      space();
      std::string key = string();
      if (j.entries.size() == kFew) {
        for (const JsonEntry& entry : j.entries) names.insert(entry.key);
      }
      const bool is_new = j.entries.size() < kFew ? j.get(key) == nullptr : names.insert(key).second;
      if (!is_new) throw Malformed{Problem::twice};
      space();
      expect(':');
      space();
      Json item = value(depth + 1);
      j.entries.push_back({std::move(key), std::move(item)});
      space();
      if (peek() == '}') {
        ++at_;
        return j;
      }
      expect(',');
    }
  }

  Json array(int depth) {
    expect('[');
    Json j = Json::of(Json::Kind::Array);
    space();
    if (peek() == ']') {
      ++at_;
      return j;
    }
    for (;;) {
      space();
      j.items.push_back(value(depth + 1));
      space();
      if (peek() == ']') {
        ++at_;
        return j;
      }
      expect(',');
    }
  }

  static bool digit(char c) {
    return c >= '0' && c <= '9';
  }

  void digits() {
    if (!digit(peek())) throw Malformed{};
    while (digit(peek())) ++at_;
  }

  Json number() {
    const std::size_t from = at_;
    if (peek() == '-') ++at_;
    if (peek() == '0') {
      ++at_;
    } else {
      digits();
    }
    bool whole = true;
    if (peek() == '.') {
      ++at_;
      digits();
      whole = false;
    }
    if (peek() == 'e' || peek() == 'E') {
      ++at_;
      if (peek() == '+' || peek() == '-') ++at_;
      digits();
      whole = false;
    }
    Json j = Json::of(Json::Kind::Number);
    j.is_whole = whole;
    if (!whole) return j;
    // Exact, or absent when it is past what an Int holds: a reader of the store refuses it either way.
    try {
      const std::string_view literal = text_.substr(from, at_ - from);
      const bool negative = literal.starts_with('-');
      rt::Int n;
      for (const char c : literal.substr(negative ? 1 : 0)) n = n * rt::Int{10} - rt::Int{c - '0'};
      j.integer = negative ? n : -n;
    } catch (const rt::Stop&) {
    }
    return j;
  }

  char32_t hex4() {
    char32_t out = 0;
    for (int k = 0; k < 4; ++k) {
      const char c = peek();
      char32_t d = 0;
      if (c >= '0' && c <= '9') {
        d = static_cast<char32_t>(c - '0');
      } else if (c >= 'a' && c <= 'f') {
        d = static_cast<char32_t>(c - 'a' + 10);
      } else if (c >= 'A' && c <= 'F') {
        d = static_cast<char32_t>(c - 'A' + 10);
      } else {
        throw Malformed{};
      }
      out = (out << 4U) | d;
      ++at_;
    }
    return out;
  }

  // `\uXXXX`, joining a surrogate pair; a lone surrogate is not text.
  char32_t unicode_escape() {
    const char32_t u = hex4();
    if (u >= 0xDC00 && u <= 0xDFFF) throw Malformed{};
    if (u < 0xD800 || u > 0xDBFF) return u;
    expect('\\');
    expect('u');
    const char32_t low = hex4();
    if (low < 0xDC00 || low > 0xDFFF) throw Malformed{};
    return 0x10000 + ((u - 0xD800) << 10U) + (low - 0xDC00);
  }

  std::string string() {
    expect('"');
    std::string out;
    for (;;) {
      if (done()) throw Malformed{};
      const char c = text_[at_++];
      if (c == '"') return out;
      if (static_cast<unsigned char>(c) < 0x20) throw Malformed{};
      if (c != '\\') {
        out.push_back(c);
        continue;
      }
      if (done()) throw Malformed{};
      switch (text_[at_++]) {
        case '"':
          out.push_back('"');
          break;
        case '\\':
          out.push_back('\\');
          break;
        case '/':
          out.push_back('/');
          break;
        case 'b':
          out.push_back('\b');
          break;
        case 'f':
          out.push_back('\f');
          break;
        case 'n':
          out.push_back('\n');
          break;
        case 'r':
          out.push_back('\r');
          break;
        case 't':
          out.push_back('\t');
          break;
        case 'u':
          rt::unicode::append(out, unicode_escape());
          break;
        default:
          throw Malformed{};
      }
    }
  }

  std::string_view text_;
  std::size_t at_ = 0;
};

}  // namespace

Json Json::of(Kind kind) {
  Json j;
  j.kind = kind;
  return j;
}

const Json* Json::get(std::string_view key) const {
  const auto found = std::ranges::find(entries, key, &JsonEntry::key);
  return found == entries.end() ? nullptr : &found->value;
}

bool is_readable(std::string_view document) {
  int depth = 0;
  bool text = false;
  bool escaped = false;
  for (const char c : document) {
    if (escaped) {
      escaped = false;
    } else if (c == '\\') {
      escaped = true;
    } else if (c == '"') {
      text = !text;
    } else if (!text && (c == '[' || c == '{')) {
      if (++depth > kMaxDepth) return false;
    } else if (!text && (c == ']' || c == '}')) {
      --depth;
    }
  }
  return true;
}

std::expected<Json, Problem> read_json(std::string_view text) {
  try {
    return Reader{text}.document();
  } catch (const Malformed& malformed) {
    return std::unexpected(malformed.why);
  }
}

}  // namespace lib::cli
