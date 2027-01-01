# frozen_string_literal: true

# External dependencies
require "logger"

# The eikogram-svg gem: the former vectory gem, renamed (the vectory name is
# retired). The Ruby hub and CLI is the claricle gem
# (https://github.com/claricle/claricle), where conversion routing lives.

# Define base error class and additional error classes
# (used in class bodies like cli.rb, so can't be autoloaded)
module Eikogram
  module Svg
    class Error < StandardError; end

    class SystemCallError < Error; end

    class NotImplementedError < Error; end

    class NotWrittenToDiskError < Error; end

    class ParsingError < Error; end

    require_relative "svg/errors"
    require_relative "svg/version"

    # Lazy load: all other internal Eikogram::Svg dependencies via autoload
    # Core utilities
    autoload :Utils, "eikogram/svg/utils"

    # The dual-engine runtime (lane 3): the native SVG model and the switch
    autoload :Native, "eikogram/svg/native"
    autoload :Runtime, "eikogram/svg/runtime"
    autoload :RuntimeSteps, "eikogram/svg/runtime_steps"

    # Format classes
    autoload :Context, "eikogram/svg/context"
    autoload :Configuration, "eikogram/svg/configuration"
    autoload :Image, "eikogram/svg/image"
    autoload :ImageResize, "eikogram/svg/image_resize"
    autoload :Datauri, "eikogram/svg/datauri"
    autoload :Vector, "eikogram/svg/vector"
    autoload :Cgm, "eikogram/svg/cgm"
    autoload :Emf, "eikogram/svg/emf"
    autoload :Eps, "eikogram/svg/eps"
    autoload :Ps, "eikogram/svg/ps"
    autoload :Png, "eikogram/svg/png"
    autoload :Gif, "eikogram/svg/gif"
    autoload :Pdf, "eikogram/svg/pdf"
    autoload :FontManifest, "eikogram/svg/font_manifest"
    autoload :PngRenderer, "eikogram/svg/png_renderer"
    autoload :SvgLinkFilter, "eikogram/svg/svg_link_filter"
    autoload :SvgInputPolicy, "eikogram/svg/svg_input_policy"
    autoload :Svg, "eikogram/svg/svg"
    autoload :SvgMapping, "eikogram/svg/svg_mapping"
    autoload :SvgDocument, "eikogram/svg/svg_document"
    autoload :SvgIdDisambiguator, "eikogram/svg/svg_id_disambiguator"
    autoload :SvgClassSuffixer, "eikogram/svg/svg_class_suffixer"
    autoload :SvgNamespaceBinding, "eikogram/svg/svg_namespace_binding"
    autoload :SvgSubtreeGraft, "eikogram/svg/svg_subtree_graft"
    autoload :SvgTransform, "eikogram/svg/svg_transform"
    autoload :SvgTransformPipeline, "eikogram/svg/svg_transform_pipeline"
    autoload :FileMagic, "eikogram/svg/file_magic"
    autoload :Publish, "eikogram/svg/publish"

    # The embedded SVG conformance lens (profiles, validation, remediation).
    autoload :Conform, "eikogram/svg/conform"

    # Define additional module methods
    # The context (configuration, UI logger) is per Ractor: Ractor-local
    # storage (Ruby 3.4+; Thread.current[] is the pre-3.4 fallback). A
    # class-level ivar raises Ractor::IsolationError in a worker Ractor.
    def self.context
      store = Ractor.current.respond_to?(:[]) ? Ractor.current : Thread.current
      store[:eikogram_svg_context] ||= Context.new
    end

    def self.ui
      context.ui
    end

    def self.root_path
      Pathname.new(File.expand_path("../..", __dir__))
    end

    def self.convert(image, format)
      image.convert(format)
    end

    def self.image_resize(img, path, maxheight, maxwidth)
      Eikogram::Svg::ImageResize.new.call(img, path, maxheight, maxwidth)
    end

    # Validate SVG content (a String of XML, or a Moxml/Leptris document)
    # against a conformance profile. The default profile is +base+; see
    # Eikogram::Svg::Conform::Profiles for the shipped profiles. Returns an
    # Eikogram::Svg::Conform::ValidationResult.
    def self.validate(svg_content, profile: :base, **options)
      Conform.validate(svg_content, profile: profile, **options)
    end

    # Validate the SVG document at +file_path+ against a conformance
    # profile. Returns an Eikogram::Svg::Conform::ValidationResult.
    def self.validate_file(file_path, profile: :base, **options)
      Conform.validate_file(file_path, profile: profile, **options)
    end
  end
end
