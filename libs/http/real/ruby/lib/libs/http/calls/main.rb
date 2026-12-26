# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): what a task asks of another machine by `http.call`.
# The same in every app that uses `http`; change the library, not this file.

require "digest"
require "openssl"
require_relative "../answer"
require_relative "client"

module Libs
  module Http
    # libs/http/README.md, "How a call leaves", says it for every language.
    module Calls
      # What a token may have in a header: printable ASCII, and no space at an end, which nobody would read.
      TOKEN = /\A[!-~](?:[ -~]*[!-~])?\z/
      NAME = /\A[A-Za-z0-9!#$%&'*+.^_`|~-]+\z/
      VALUE = /\A(?:[!-~](?:[\t -~]*[!-~])?)?\z/
      # What stands here, or says who asks, or would change where the request ends: no name that a program gives.
      OWN = %w[host connection content-length transfer-encoding accept-encoding expect te trailer upgrade
               proxy-authorization webhook-id webhook-timestamp webhook-signature].freeze
      # These carry a secret, so they come from `bearer` and `keys`.
      SECRET = %w[authorization cookie].freeze

      # The parts of an address, which a `Url` writes in one way. `all` stands between the scheme and the path, `at` is the
      # host and the port of it, `target` the path and the query. By hand, for what Ruby's `URI` does not take it says whole,
      # and some addresses are secrets.
      Parts = Data.define(:scheme, :all, :at, :host, :port, :target) do
        def self.of(url)
          scheme, rest = url.split("://", 2)
          all, target = rest.sub(/#.*/m, "").match(%r{\A([^/?]*)(.*)\z}m).captures
          # One with a name and a password in it does not leave, but the line that says so has its host.
          at = all.sub(/\A.*@/m, "")
          host, port = at.match(/\A(.*?)(?::([0-9]+))?\z/m).captures
          new(scheme:, all:, at:, host:, port: port&.to_i || (scheme == "https" ? 443 : 80), target:)
        end
      end

      def self.serves?(name) = name.start_with?("http.")

      # The value of the operation, of the type `gives`, or nil when the call was lost.
      def self.call(name, key, args, gives)
        began = Client.now
        call = name == "http.refuse" ? args.first : args.first.call
        case name
        # It is over at once and nothing leaves by it, so whoever is killed before `http.answer` has asked nobody.
        when "http.send" then Spec::Ok.new(nil)
        when "http.refuse" then raise Lost, args.last.variant_name == "Inside" ? "inside" : "request"
        else answered(call, key, gives)
        end
      rescue Lost => e
        Cli::Waits.log(line(call, key, e.message, Client.now - began))
      end

      def self.answered(call, key, gives)
        status, body = Client.exchange(request(call, id(key), Time.now.to_i))
        Spec::Ok.new(gives.new(status, body))
      end

      # The same each time this step of this run is asked again, and of no other step, run or store.
      def self.id(key) = Digest::SHA256.hexdigest("#{key.store}/#{key.run}")[0, 32]

      # What `permit` of libs/http/contract.slg asks of all but the host, once more where a request leaves: whoever comes
      # here by another way writes no header line of their own and sends no secret in the clear.
      # scripts/strangers/requests.ts asks both the same.
      def self.may_leave?(call)
        to = Parts.of(call.url)
        tokens = [*(call.bearer.value unless call.bearer == Spec::NONE), *call.keys.values]
        %w[https http].include?(to.scheme) && !to.all.include?("@") && names?(call) &&
          (call.method_.variant_name != "Get" || call.body.empty?) &&
          call.headers.values.all? { |value| value.match?(VALUE) } && tokens.all? { |token| token.match?(TOKEN) } &&
          (to.scheme == "https" || call.inside || tokens.empty?)
      end

      def self.names?(call)
        given = [*call.headers.keys, *call.keys.keys]
        names = given.map(&:downcase)
        given.all? { |name| name.match?(NAME) } && (names & OWN).empty? && names.uniq.size == names.size &&
          (call.headers.keys.map(&:downcase) & SECRET).empty?
      end

      # `seconds`: the time that a signature is of.
      def self.request(call, id, seconds)
        raise Lost, "request" unless may_leave?(call)

        to = Parts.of(call.url)
        # Before a name is looked up, and before a proxy is asked, who looks it up itself.
        raise Lost, "inside" unless call.inside || Address.public_host?(to.host)

        verb = call.method_.variant_name.upcase
        own = [*call.headers, *call.keys]
        Client::Request.new(verb:, is_secure: to.scheme == "https", host: to.host, port: to.port, target: to.target,
                            headers: [%w[Connection close], *said(call, verb, id, seconds, own), *own],
                            body: call.body, is_inside: call.inside)
      end

      # What the runtime says itself, but where the program has said it.
      def self.said(call, verb, id, seconds, own)
        given = own.to_h { |name, value| [name.downcase, value] }
        name = given.fetch("idempotency-key", id)
        lines = [%w[User-Agent spec-lang]]
        if verb != "GET"
          lines << ["Content-Type", "text/plain; charset=utf-8"] unless call.body.empty?
          lines << ["Content-Length", call.body.bytesize.to_s] << ["Idempotency-Key", id]
        end
        lines.reject! { |header, _| given.key?(header.downcase) }
        lines << ["Authorization", "Bearer #{call.bearer.value}"] unless call.bearer == Spec::NONE
        lines.concat(signature(call.signed.value, name, seconds, call.body)) unless call.signed == Spec::NONE
        lines
      end

      # The three headers of Standard Webhooks.
      def self.signature(secret, name, seconds, body)
        key = secret.delete_prefix("whsec_").unpack1("m")
        signed = OpenSSL::HMAC.digest("SHA256", key, "#{name}.#{seconds}.#{body}")
        [["Webhook-Id", name], ["Webhook-Timestamp", seconds.to_s], ["Webhook-Signature", "v1,#{[signed].pack("m0")}"]]
      end

      # Why no reply came, for whoever runs the app. No path, no query, no header and no body: each may be a secret.
      def self.line(call, key, why, took)
        to = Parts.of(call.url)
        members = { "at" => Time.now.utc.strftime("%Y-%m-%dT%H:%M:%S.%LZ"), "calls" => "#{to.scheme}://#{to.at}",
                    "task" => key.run[%r{\A[^/]*}], "key" => id(key), "why" => why }
        said = members.map { |name, text| "\"#{name}\":#{Answers.quote(text)}" }
        "{#{said.join(",")},\"ms\":#{format("%.1f", took * 1000)}}"
      end

      private_class_method :answered, :id, :may_leave?, :names?, :request, :said, :signature, :line
    end
  end
end
