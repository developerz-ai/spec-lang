# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): one request to another machine and its reply.
# The same in every app that uses `http`; change the library, not this file.

require "ipaddr"
require "openssl"
require "socket"
require "uri"
require_relative "address"
require_relative "reply"

module Libs
  module Http
    # No reply came. The message is the word that says why.
    class Lost < StandardError; end

    # On a connection of its own. libs/http/README.md, "How a call leaves", says it for every language.
    module Client
      # `host` is as the address has it, an IPv6 one in its brackets; `target` the path and the query; `headers` all that
      # leave but `Host`, in their order; `is_inside` whether a machine that not everybody reaches may be asked.
      Request = Data.define(:verb, :is_secure, :host, :port, :target, :headers, :body, :is_inside) do
        def authority = port == (is_secure ? 443 : 80) ? host : "#{host}:#{port}"
      end

      CONNECT = 10
      WHOLE = 60

      # Where the systems keep the roots that they trust: Debian, Fedora, SUSE, Alpine and macOS.
      ROOTS = %w[
        /etc/ssl/certs/ca-certificates.crt /etc/pki/tls/certs/ca-bundle.crt /etc/ssl/ca-bundle.pem /etc/ssl/cert.pem
      ].freeze

      # The addresses of a name, none where it has none.
      BY_SYSTEM = lambda do |host, seconds|
        Addrinfo.getaddrinfo(host, nil, nil, :STREAM, timeout: seconds).map(&:ip_address).uniq
      rescue SocketError, IOError, SystemCallError
        []
      end

      # The status and the body of the reply. Raises `Lost` for every end without one. `env`: where the proxy and the roots
      # are named.
      def self.exchange(request, env: ENV, resolve: BY_SYSTEM)
        began = now
        proxy = Proxy.of(request, env)
        socket = connection(request, proxy, env, resolve, began + CONNECT)
        wire = Reply.new(socket, began + WHOLE, is_secure: request.is_secure)
        wire.write(bytes(request, proxy))
        wire.reply
      ensure
        socket&.close
      end

      def self.now = Process.clock_gettime(Process::CLOCK_MONOTONIC)

      # The bytes of a request. To a proxy that passes it on, its first line has the whole address.
      def self.bytes(request, proxy)
        passed_on = proxy && !request.is_secure
        target = passed_on ? "http://#{request.authority}#{request.target}" : request.target
        lines = ["#{request.verb} #{target} HTTP/1.1", "Host: #{request.authority}"]
        lines << "Proxy-Authorization: #{proxy.authorization}" if passed_on && proxy.authorization
        request.headers.each { |name, value| lines << "#{name}: #{value}" }
        "#{lines.join("\r\n")}\r\n\r\n".b << request.body.b
      end

      # Connects, through the proxy if there is one, and has TLS where the address asks for it.
      def self.connection(request, proxy, env, resolve, until_)
        to = proxy || request
        host = bare(to.host)
        # Looked up once: what is connected to is an address that was asked about, wherever the name leads a moment later.
        addresses = address?(host) ? [host] : resolve.call(host, until_ - now)
        raise Lost, proxy ? "proxy" : "address" if addresses.empty?
        raise Lost, "inside" unless proxy || request.is_inside || addresses.all? { |one| Address.public?(one) }

        plain = first_of(addresses, to.port, until_) or raise Lost, proxy ? "proxy" : "connect"
        return plain unless request.is_secure

        tunnel(plain, request, proxy, until_) if proxy
        secured(plain, bare(request.host), env, until_)
      rescue Lost
        plain&.close
        raise
      end

      def self.bare(host) = host.delete_prefix("[").delete_suffix("]")

      # A `Url` writes four numbers and nothing else for an IPv4 address, and no name has a colon.
      def self.address?(host) = host.match?(/\A[0-9.]+\z|:/)

      # A connection to the first of the addresses that takes one.
      def self.first_of(addresses, port, until_)
        addresses.each_with_index do |address, i|
          # One that says nothing leaves time for the others.
          share = (until_ - now) / (addresses.size - i)
          return if share <= 0

          socket = Socket.tcp(address, port, connect_timeout: share)
          socket.setsockopt(Socket::IPPROTO_TCP, Socket::TCP_NODELAY, 1)
          return socket
        rescue SystemCallError, SocketError, IOError
          next
        end
        nil
      end

      # Asks a proxy for a way to that machine, on which it sees nothing but bytes.
      def self.tunnel(plain, request, proxy, until_)
        to = "#{request.host}:#{request.port}"
        own = "Proxy-Authorization: #{proxy.authorization}\r\n" if proxy.authorization
        wire = Reply.new(plain, until_, is_secure: false)
        wire.write("CONNECT #{to} HTTP/1.1\r\nHost: #{to}\r\n#{own}\r\n")
        status, = wire.reply(has_body: false)
        raise Lost, "proxy" unless status.between?(200, 299) && wire.read?
      rescue Lost
        raise Lost, "proxy"
      end

      # TLS on a connection, with whoever proves to be this host.
      def self.secured(plain, host, env, until_)
        context = OpenSSL::SSL::SSLContext.new
        context.set_params(verify_mode: OpenSSL::SSL::VERIFY_PEER, cert_store: roots(env))
        context.min_version = OpenSSL::SSL::TLS1_2_VERSION
        # Many end without the end that TLS has for it. What came before is whole by its own length, or is broken.
        context.options |= OpenSSL::SSL::OP_IGNORE_UNEXPECTED_EOF
        socket = OpenSSL::SSL::SSLSocket.new(plain, context)
        socket.sync_close = true
        socket.hostname = host unless address?(host)
        shake_hands(socket, plain, until_)
        raise Lost, "certificate" unless of?(socket.peer_cert, host)

        socket
      rescue OpenSSL::SSL::SSLError
        raise Lost, "certificate" if socket.nil? || socket.verify_result != OpenSSL::X509::V_OK || socket.peer_cert

        raise Lost, "connect"
      rescue SystemCallError, IOError
        raise Lost, "connect"
      end

      # Whether the certificate is of this host: by one of the names that it is for, as others read them (RFC 9525), and
      # Ruby's own check does not. An address is one only as an address, and a `*` is one whole label before two others.
      def self.of?(certificate, host)
        names = certificate.extensions.select { |one| one.oid == "subjectAltName" }.flat_map do |one|
          OpenSSL::ASN1.decode(one.value_der).value.map { |name| [name.tag, name.value] }
        end
        return names.include?([7, IPAddr.new(host).hton]) if address?(host)

        first, rest = host.downcase.split(".", 2)
        wild = "*.#{rest}" if rest&.include?(".") && !first.empty?
        names.any? { |tag, name| tag == 2 && [host.downcase, wild].include?(name.downcase) }
      rescue OpenSSL::ASN1::ASN1Error
        # Names that nobody can read are of no host.
        false
      end

      def self.shake_hands(socket, plain, until_)
        loop do
          waits = socket.connect_nonblock(exception: false)
          return if waits == socket

          left = until_ - now
          ready = left.positive? && (waits == :wait_readable ? plain.wait_readable(left) : plain.wait_writable(left))
          raise Lost, "connect" unless ready
        end
      end

      # The certificates that are trusted: those of the file that `SSL_CERT_FILE` names, else the system's.
      def self.roots(env)
        named = env["SSL_CERT_FILE"].to_s
        file = named.empty? ? ROOTS.find { |path| File.exist?(path) } : named
        raise Lost, "certificate" if file.nil?

        OpenSSL::X509::Store.new.tap { |store| store.add_file(file) }
      rescue OpenSSL::X509::StoreError
        raise Lost, "certificate"
      end

      private_class_method :bytes, :connection, :bare, :address?, :first_of, :tunnel, :secured, :of?, :shake_hands, :roots

      # The proxy that the environment names for a request, if it names one. `authorization` is what it is told of who asks.
      Proxy = Data.define(:host, :port, :authorization) do
        def self.of(request, env)
          # A server that is started for each request has a header `Proxy` as HTTP_PROXY: only the small one counts.
          names = request.is_secure ? %w[https_proxy HTTPS_PROXY] : %w[http_proxy]
          said = first(names, env)
          return if said.nil? || left_out?(request.host.downcase, first(%w[no_proxy NO_PROXY], env).to_s)

          url = URI.parse(said.include?("://") ? said : "http://#{said}")
          raise Lost, "proxy" unless url.instance_of?(URI::HTTP) && url.host

          own = "#{URI::RFC2396_PARSER.unescape(url.user.to_s)}:#{URI::RFC2396_PARSER.unescape(url.password.to_s)}"
          new(host: url.host, port: url.port, authorization: own == ":" ? nil : "Basic #{[own].pack("m0")}")
        rescue URI::InvalidURIError
          raise Lost, "proxy"
        end

        def self.first(names, env) = names.map { |name| env[name] }.find { |value| value && !value.empty? }

        def self.left_out?(host, list)
          list.split(",").any? do |part|
            kept = part.strip.downcase.delete_prefix(".")
            kept == "*" || (!kept.empty? && (host == kept || host.end_with?(".#{kept}")))
          end
        end
      end
    end
  end
end
