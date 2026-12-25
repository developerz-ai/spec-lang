// The `http` library's runtime for C++ (libs/http/real/cpp): HTTP/1.1 as it stands on the wire. Strict, for whoever stands
// between a client and this server must not read one request where it reads two: whatever could be read in two ways is
// refused, and the connection ends.
#ifndef LIB_HTTP_WIRE_HPP
#define LIB_HTTP_WIRE_HPP

#include <chrono>
#include <cstddef>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/cli/file.hpp"
#include "lib/http/answer.hpp"

namespace lib::http {

using Clock = std::chrono::steady_clock;

// libs/http/README.md, Limits of a request.
inline constexpr std::size_t kMostHead = 16 * std::size_t{1024};
inline constexpr std::size_t kMostHeaders = 100;
inline constexpr std::size_t kMostBody = std::size_t{1024} * 1024;
inline constexpr std::chrono::seconds kPatience{10};

// Why a request is none, by the status that says so.
struct Bad {
  int status;
};
// The connection is over, or what came took too long.
struct Gone {};

// A request without its body.
struct Head {
  std::string method;
  // The path and what follows it, as it was sent.
  std::string target;
  // By their names in lower case, in the order in which they came.
  std::vector<std::pair<std::string, std::string>> headers;
  // Of its body; none for one that comes in chunks.
  std::optional<std::size_t> length = 0;
  // The connection goes on after it.
  bool goes_on = true;

  // The header with this name; one that came several times is one, with commas.
  std::optional<std::string> header(std::string_view name) const;
  friend bool operator==(const Head&, const Head&) = default;
};

std::string lower(std::string_view text);
// Without the spaces and tabs around it.
std::string_view trimmed(std::string_view text);

// The head that the bytes begin with and where it ends; none when more has to come. Throws Bad.
std::optional<std::pair<Head, std::size_t>> read_head(std::string_view bytes);

// The chunks of a body that have come.
class Chunks {
 public:
  // Takes what `bytes` begin with, and says whether the last chunk is over. Throws Bad.
  bool take(std::string& bytes);

  std::string body;

 private:
  // What comes next: a size, `left_` bytes of a chunk, or the end of the line behind it, which is the last where it had none.
  enum class Next { Size, Bytes, End };
  Next next_ = Next::Size;
  std::size_t left_ = 0;
  bool is_last_ = false;
};

// The bytes of an answer; a value of the program is in its body alone. `is_head`: the length of the body, and not the body.
std::string written(const Answer& answer, bool is_head, bool is_last);

// A connection, and what was read of it that no request has taken yet. Each throws Gone and Bad.
class Wire {
 public:
  explicit Wire(cli::UniqueFd socket);

  // The next request without its body, which has to be there in time with it.
  Head head(Clock::time_point end);
  std::string body(const Head& head, Clock::time_point end);
  void write(std::string_view bytes);
  // Ends the connection. What was sent and not read is read first, or the answer could be lost with it.
  void end();

 private:
  // Reads what there is, until `end` at the latest.
  void more(Clock::time_point end);

  cli::UniqueFd socket_;
  std::string read_;
};

}  // namespace lib::http

#endif  // LIB_HTTP_WIRE_HPP
