// The `cli` library's runtime for C++ (libs/cli/real/cpp): the store's file and its lock.
#include "lib/cli/file.hpp"

#include <fcntl.h>
#include <signal.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>

#include <algorithm>
#include <cerrno>
#include <charconv>
#include <cstdint>
#include <filesystem>
#include <mutex>
#include <random>
#include <system_error>
#include <thread>
#include <utility>
#include <vector>

namespace lib::cli {

UniqueFd::UniqueFd(UniqueFd&& other) noexcept : fd_(std::exchange(other.fd_, -1)) {}

UniqueFd& UniqueFd::operator=(UniqueFd&& other) noexcept {
  if (this != &other) {
    if (fd_ >= 0) ::close(fd_);
    fd_ = std::exchange(other.fd_, -1);
  }
  return *this;
}

UniqueFd::~UniqueFd() {
  // An error here has no reader; close() is the checked path.
  if (fd_ >= 0) ::close(fd_);
}

bool UniqueFd::close() noexcept {
  const int fd = std::exchange(fd_, -1);
  return fd < 0 || ::close(fd) == 0;
}

bool write_all(int fd, std::string_view bytes) {
  while (!bytes.empty()) {
    const ssize_t n = ::write(fd, bytes.data(), bytes.size());
    if (n < 0) {
      if (errno == EINTR) {
        continue;
      }
      return false;
    }
    bytes.remove_prefix(static_cast<std::size_t>(n));
  }
  return true;
}

namespace {

std::string directory_of(const std::string& path) {
  const auto slash = path.rfind('/');
  if (slash == std::string::npos) {
    return ".";
  }
  return slash == 0 ? "/" : path.substr(0, slash);
}

// Until the bytes are on the disk. On macOS `fsync(2)` leaves them in a memory of the disk, and only `F_FULLFSYNC` asks for
// more; a file system that does not know that, as a network share, has `fsync` alone.
bool flush(int fd) {
#ifdef __APPLE__
  if (::fcntl(fd, F_FULLFSYNC) != -1) return true;
  if (errno != ENOTSUP) return false;
#endif
  return ::fsync(fd) == 0;
}

// Removes the temporary file unless the rename consumed it.
class TmpFile {
 public:
  explicit TmpFile(std::string path) : path_(std::move(path)) {}
  TmpFile(const TmpFile&) = delete;
  TmpFile& operator=(const TmpFile&) = delete;
  ~TmpFile() {
    if (!renamed_) {
      ::unlink(path_.c_str());
    }
  }
  [[nodiscard]] const std::string& path() const noexcept {
    return path_;
  }
  void mark_renamed() noexcept {
    renamed_ = true;
  }

 private:
  std::string path_;
  bool renamed_ = false;
};

// Holds back the signals that end a process by default (SIGINT, SIGTERM, SIGHUP, SIGQUIT) while it lives:
// one that arrives meanwhile is delivered when it ends, after the temporary file is renamed or removed.
// So a signal never leaves a temporary file behind or a store half replaced. SIGKILL cannot be held back;
// it can leave the temporary file, never a torn store.
class SignalsHeld {
 public:
  SignalsHeld() noexcept {
    sigset_t held;
    sigemptyset(&held);
    sigaddset(&held, SIGINT);
    sigaddset(&held, SIGTERM);
    sigaddset(&held, SIGHUP);
    sigaddset(&held, SIGQUIT);
    active_ = ::sigprocmask(SIG_BLOCK, &held, &before_) == 0;
  }
  SignalsHeld(const SignalsHeld&) = delete;
  SignalsHeld& operator=(const SignalsHeld&) = delete;
  ~SignalsHeld() {
    if (active_) {
      ::sigprocmask(SIG_SETMASK, &before_, nullptr);
    }
  }

 private:
  sigset_t before_{};
  bool active_ = false;
};

}  // namespace

std::expected<std::optional<std::string>, StoreError> read_file(const std::string& path) {
  UniqueFd fd(::open(path.c_str(), O_RDONLY | O_CLOEXEC));
  if (!fd) {
    if (errno == ENOENT) {
      return std::optional<std::string>{};
    }
    return std::unexpected(StoreError::Unreadable);
  }
  struct stat info{};
  if (::fstat(fd.get(), &info) != 0 || !S_ISREG(info.st_mode)) {
    return std::unexpected(StoreError::Unreadable);
  }
  std::string bytes;
  bytes.resize(static_cast<std::size_t>(info.st_size) + 1);  // +1 sees growth without a 2nd stat
  std::size_t used = 0;
  for (;;) {
    if (used == bytes.size()) {
      bytes.resize(bytes.size() * 2);
    }
    const ssize_t n = ::read(fd.get(), bytes.data() + used, bytes.size() - used);
    if (n < 0) {
      if (errno == EINTR) {
        continue;
      }
      return std::unexpected(StoreError::Unreadable);
    }
    if (n == 0) {
      break;
    }
    used += static_cast<std::size_t>(n);
  }
  bytes.resize(used);
  return std::optional<std::string>(std::move(bytes));
}

std::optional<Mark> mark_of(const std::string& path) {
  struct stat info{};
  if (::stat(path.c_str(), &info) != 0) return std::nullopt;
#ifdef __APPLE__
  const struct timespec written = info.st_mtimespec;
#else
  const struct timespec written = info.st_mtim;
#endif
  return Mark{static_cast<std::uint64_t>(info.st_ino), written.tv_sec, written.tv_nsec, info.st_size};
}

namespace {

// Whether `name` is `<own>.<pid>.tmp` of a process that is there no more.
bool is_left(std::string_view name, std::string_view own) {
  if (!name.starts_with(own) || !name.ends_with(".tmp")) return false;
  name.remove_prefix(own.size());
  name.remove_suffix(4);
  if (!name.starts_with('.')) return false;
  name.remove_prefix(1);
  pid_t pid = 0;
  const auto read = std::from_chars(name.data(), name.data() + name.size(), pid);
  if (read.ec != std::errc{} || read.ptr != name.data() + name.size() || pid <= 0 || name.front() == '0') return false;
  return ::kill(pid, 0) != 0 && errno == ESRCH;
}

}  // namespace

void sweep(const std::string& path) {
  const std::size_t slash = path.rfind('/');
  const std::string own = slash == std::string::npos ? path : path.substr(slash + 1);
  // A folder that nobody may list keeps them, and takes the store all the same.
  std::error_code failed;
  std::vector<std::string> all;
  for (std::filesystem::directory_iterator file{directory_of(path), failed}, end; !failed && file != end;
       file.increment(failed)) {
    if (is_left(file->path().filename().native(), own)) all.push_back(file->path().native());
  }
  for (const std::string& left : all) ::unlink(left.c_str());
}

std::expected<void, StoreError> replace_atomically(const std::string& path, std::string_view bytes) {
  static std::once_flag swept;
  std::call_once(swept, [&] { sweep(path); });
  // Declared first, so it ends last: after the temporary file is renamed or removed on every path.
  const SignalsHeld held;
  TmpFile tmp(path + "." + std::to_string(::getpid()) + ".tmp");
  // Before anything is changed. One that its owner may write and not list cannot be flushed, and takes the store all the
  // same; whatever else keeps it shut, as when no more files may be open, keeps the store as it is.
  const UniqueFd folder(::open(directory_of(path).c_str(), O_RDONLY | O_DIRECTORY | O_CLOEXEC));
  if (!folder && errno != EACCES) return std::unexpected(StoreError::Unwritable);
  // Nobody but its owner may open it. One that a killed process has left could be open to others: this is a new one.
  ::unlink(tmp.path().c_str());
  UniqueFd fd(::open(tmp.path().c_str(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600));
  if (!fd || !write_all(fd.get(), bytes) || !flush(fd.get()) || !fd.close()) {
    return std::unexpected(StoreError::Unwritable);
  }
  if (::rename(tmp.path().c_str(), path.c_str()) != 0) {
    return std::unexpected(StoreError::Unwritable);
  }
  tmp.mark_renamed();
  // So that the new name outlives a power cut too. The store is the new one for everybody by now, so a folder that cannot be
  // flushed is no write that failed.
  if (folder) (void)flush(folder.get());
  return {};
}

// The pause before the second try. Each after it is twice as long, up to the longest.
constexpr std::chrono::microseconds kFirstPause{1'000};
constexpr std::chrono::microseconds kLongestPause{50'000};

std::expected<Lock, StoreError> acquire(const std::string& lock_path, LockMode mode,
                                        std::chrono::milliseconds patience) {
  const int access = mode == LockMode::Exclusive ? O_RDWR : O_RDONLY;
  UniqueFd fd(::open(lock_path.c_str(), access | O_CREAT | O_CLOEXEC, 0600));
  if (!fd) {
    return std::unexpected(StoreError::Unwritable);
  }
  const int operation = (mode == LockMode::Exclusive ? LOCK_EX : LOCK_SH) | LOCK_NB;
  const auto deadline = std::chrono::steady_clock::now() + patience;
  std::minstd_rand chance{std::random_device{}()};
  std::chrono::microseconds pause = kFirstPause;
  for (;;) {
    if (::flock(fd.get(), operation) == 0) {
      return Lock(std::move(fd));
    }
    if (errno == EINTR) {
      continue;
    }
    if (errno != EWOULDBLOCK) {
      return std::unexpected(StoreError::Unwritable);
    }
    const auto left =
        std::chrono::duration_cast<std::chrono::microseconds>(deadline - std::chrono::steady_clock::now());
    if (left.count() <= 0) {
      return std::unexpected(StoreError::Contended);
    }
    // A random part, from half to all, so that those who wait do not all try at once.
    std::uniform_int_distribution<std::int64_t> part(pause.count() / 2, pause.count());
    std::this_thread::sleep_for(std::min(std::chrono::microseconds{part(chance)}, left));
    pause = std::min(2 * pause, kLongestPause);
  }
}

}  // namespace lib::cli
