// The `http` library's runtime for C++ (libs/http/real/cpp): the reply of another machine as it stands on the wire. What one
// may be, libs/http/README.md says for every language.
#ifndef LIB_HTTP_CALLS_REPLY_HPP
#define LIB_HTTP_CALLS_REPLY_HPP

#include <span>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "lib/http/calls/client.hpp"
#include "lib/http/wire.hpp"

namespace lib::http {

// A connection to another machine. Each throws Lost when the time is over.
class Channel {
 public:
  Channel() = default;
  Channel(const Channel&) = delete;
  Channel& operator=(const Channel&) = delete;
  virtual ~Channel() = default;

  // How many bytes came; 0 when none will come any more.
  virtual std::size_t read(std::span<char> into, Clock::time_point until) = 0;
  virtual void write(std::string_view bytes, Clock::time_point until) = 0;
};

class Reader {
 public:
  Reader(Channel& channel, bool is_secure, Clock::time_point until)
      : channel_(channel), is_secure_(is_secure), until_(until) {}

  // Nothing of it is there before all of it is. Throws Lost.
  Reply reply(bool has_body);
  // Whether nothing came that nobody has read.
  [[nodiscard]] bool is_all_read() const {
    return read_.empty();
  }

 private:
  struct Heard {
    int status;
    // By their names in lower case, in the order in which they came.
    std::vector<std::pair<std::string, std::string>> headers;
  };

  // `most`: so many bytes may still come of heads; what this one took is taken off.
  Heard head(std::size_t& most);
  std::string body(const Heard& heard);
  std::string chunks();
  // What stands before these bytes, which are read with it: `most` of them all together.
  std::string up_to(std::string_view end, std::size_t most);
  std::string exactly(std::size_t size);
  // Waits until more bytes are there; false when none will come.
  bool more();

  Channel& channel_;
  bool is_secure_;
  Clock::time_point until_;
  std::string read_;
};

}  // namespace lib::http

#endif  // LIB_HTTP_CALLS_REPLY_HPP
