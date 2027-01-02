# frozen_string_literal: true

# The Ruby runtime of the `http` library (libs/http/real/ruby): whether everybody reaches an address, and a host as it is
# written.
# The same in every app that uses `http`; change the library, not this file.

require "ipaddr"

module Libs
  module Http
    # The tables are those of libs/http/contract.slg.
    module Address
      nets = ->(written) { written.map { |net| IPAddr.new(net) }.freeze }

      # What is special of IPv4.
      KEPT_4 = nets.call(%w[
        0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24
        192.31.196.0/24 192.52.193.0/24 192.88.99.0/24 192.168.0.0/16 192.175.48.0/24 198.18.0.0/15 198.51.100.0/24
        203.0.113.0/24 224.0.0.0/4 240.0.0.0/4
      ])
      # What IANA has given out of IPv6, and what is special of it.
      GIVEN_6 = nets.call(%w[
        2001:200::/23 2001:400::/22 2001:800::/21 2001:1200::/23 2001:1400::/22 2001:1800::/21 2001:2000::/19
        2001:4000::/21 2001:4800::/22 2001:4c00::/23 2001:5000::/20 2001:8000::/18 2003::/18 2400::/11 2600::/12
        2610::/23 2620::/23 2630::/12 2800::/12 2a00::/11 2c00::/12
      ])
      KEPT_6 = nets.call(%w[
        2001:db8::/32 2620:4f:8000::/48
      ])

      # `address`: as a resolver gives it, without brackets.
      def self.public?(address)
        ip = IPAddr.new(address[/\A[^%]*/])
        return KEPT_4.none? { |net| net.include?(ip) } if ip.ipv4?

        GIVEN_6.any? { |net| net.include?(ip) } && KEPT_6.none? { |net| net.include?(ip) }
      end

      # The names that nobody can register, and what networks and their resolvers call themselves.
      KEPT_NAMES = %w[
        alt arpa invalid local localhost onion test internal corp home mail intranet lan private localdomain svc consul
      ].freeze
      # Letters, digits and `-` between them, 63 at most; at least two of these, and the last one without a digit.
      NAME = /\A(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+([a-z]{2,63})\z/

      # Whether a host is an address and no name: a `Url` writes four numbers for one of IPv4, and no name has a colon.
      def self.written?(host) = host.match?(/\A(?:\d+\.){3}\d+\z|:/)

      # `is_public` of the contract, of a host as a `Url` writes it: in small letters, an address in one way, and no `xn--`.
      def self.public_host?(host)
        return public?(host.delete_prefix("[").delete_suffix("]")) if written?(host)

        last = host[NAME, 1]
        !last.nil? && host.size <= 253 && !KEPT_NAMES.include?(last)
      end
    end
  end
end
