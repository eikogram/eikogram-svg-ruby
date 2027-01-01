# frozen_string_literal: true

require "eikogram/svg"

require "lutaml/model"
require "lutaml/yaml/adapter/yeptris_adapter"
require "yeptris/psych"

# lens_core is optional (0.2.5 shipped it as a hard dependency while the
# gem is still unpublished, which made every fresh resolve unsolvable).
# When present it renders the canonical diagnostics reports; when absent
# the plain structural serializers answer instead.
begin
  require "lens_core"
rescue LoadError
  nil
end

require_relative "conform/adapter_configuration"
require_relative "conform/constants"

Eikogram::Svg::Conform::AdapterConfiguration.configure
require_relative "conform/profile"
require_relative "conform/profiles"
require_relative "conform/document"
require_relative "conform/font_inventory"
require_relative "conform/sax_document"
require_relative "conform/element_proxy"
require_relative "conform/errors/validation_issue"
require_relative "conform/errors/validation_notice"
require_relative "conform/validation_context"
require_relative "conform/validation_result"
require_relative "conform/validator"
require_relative "conform/conformance_report"
require_relative "conform/batch_report"
require_relative "conform/requirements"
require_relative "conform/references"
require_relative "conform/remediations"
require_relative "conform/remediation_result"
require_relative "conform/remediation_engine"
require_relative "conform/remediation_runner"
require_relative "conform/fixer"
require_relative "conform/external_checkers"

module Eikogram
  module Svg
    module Conform
      # The native lutaml-model loader loses binary decoding and accepts Ruby
      # object tags. Keep its permitted classes, using yeptris's safe loader.
      module ModelYamlSafeLoad
        def parse(yaml, _options = {})
          Yeptris::Psych.safe_load(
            yaml, permitted_classes: Lutaml::Yaml::Adapter::StandardAdapter::PERMITTED_CLASSES
          )
        rescue Yeptris::Psych::SyntaxError => e
          # Preserve the adapter's Psych error boundary so lutaml-model wraps
          # malformed input in InvalidFormatError as it does for other formats.
          raise syntax_error(e)
        rescue Yeptris::Psych::AliasesError
          raise ::Psych::AliasesNotEnabled
        end
      end

      # Keep stored YAML byte-compatible until yeptris's emitter matches the
      # standard adapter for non-BMP text. Reads still use yeptris throughout.
      module ModelYamlStableDump
        def to_yaml(options = {})
          Lutaml::Yaml::Adapter::StandardAdapter.new(@attributes).to_yaml(options)
        end
      end

      Lutaml::Yaml::Adapter::YeptrisAdapter.singleton_class.prepend(ModelYamlSafeLoad)
      Lutaml::Yaml::Adapter::YeptrisAdapter.prepend(ModelYamlStableDump)

      class Error < StandardError; end
      class ParseError < Error; end
      class ValidationError < Error; end
      class ProfileError < Error; end
      class RuleError < Error; end

      # True when the optional lens_core diagnostics renderer is installed.
      def self.lens_core_available?
        LENS_CORE_AVAILABLE
      end

      require_relative "conform/diagnostics/lens_core_adapter"

      # Whether the optional lens_core diagnostics renderer is installed.
      #
      # GLOBAL READ-ONLY: decided once while this gem loads — the adapter
      # required above already loads lens_core, so a second +require+ is a
      # no-op. The lazy class ivar memo this replaces raised
      # Ractor::IsolationError from a worker Ractor, which cannot +require+ the
      # gem for itself.
      LENS_CORE_AVAILABLE = begin
        require "lens_core"
        true
      rescue LoadError
        false
      end

      # Autoload core classes
      autoload :CoverageMatrix, "eikogram/svg/conform/coverage_matrix"
      autoload :YamlIO, File.expand_path("conform/yaml_io", __dir__)
      autoload :Validator, File.expand_path("conform/validator", __dir__)
      autoload :Fixer, "eikogram/svg/conform/fixer"
      autoload :RemediationEngine, "eikogram/svg/conform/remediation_engine"
      autoload :ConformanceReport,
               File.expand_path("conform/conformance_report", __dir__)
      autoload :BatchReport,
               File.expand_path("conform/batch_report", __dir__)
      autoload :ReportComparator,
               File.expand_path("conform/report_comparator", __dir__)
      autoload :NamespaceRemediation, "eikogram/svg/conform/namespace_remediation"
      autoload :XmlWellFormedness, "eikogram/svg/conform/xml_well_formedness"
      autoload :Cli, "eikogram/svg/conform/cli"

      # Autoload command classes
      module Commands
        autoload :Check, "eikogram/svg/conform/commands/check"
        autoload :Compare, "eikogram/svg/conform/commands/compare"
        autoload :Compatibility,
                 File.expand_path("conform/commands/compatibility", __dir__)
        autoload :GenerateReports,
                 File.expand_path("conform/commands/generate_reports", __dir__)
        autoload :Profiles, "eikogram/svg/conform/commands/profiles"
      end

      # Convenience method to create a new validator
      def self.validator
        Validator.new
      end

      # Validate a file with the specified profile
      def self.validate_file(file_path, profile: :svg_1_2_rfc, **options)
        validator.validate_file(file_path, profile: profile, **options)
      end

      # Validate SVG content with the specified profile
      def self.validate(svg_content, profile: :svg_1_2_rfc, **options)
        validator.validate(svg_content, profile: profile, **options)
      end

      # Image quality analysis
      autoload :ImageQualityAnalyzer, "eikogram/svg/conform/image_quality_analyzer"
      autoload :SvgQualityReport, "eikogram/svg/conform/quality_report"
      autoload :SvgQualityBatchReport, "eikogram/svg/conform/quality_report"
      autoload :TerminalTheme, "eikogram/svg/conform/quality_report"

      # Quality metrics sub-system
      module QualityMetrics
        autoload :Configuration, "eikogram/svg/conform/quality_metrics/configuration"
        autoload :ErrorAnalyzer, "eikogram/svg/conform/quality_metrics/error_analyzer"
        autoload :FeatureDetector, "eikogram/svg/conform/quality_metrics/feature_detector"
        autoload :ComplexityCalculator,
                 "eikogram/svg/conform/quality_metrics/complexity_calculator"
        autoload :QualityCalculator,
                 "eikogram/svg/conform/quality_metrics/quality_calculator"
        autoload :ErrorBreakdown, "eikogram/svg/conform/quality_metrics/error_breakdown"
        autoload :FeatureFlags, "eikogram/svg/conform/quality_metrics/feature_flags"
        autoload :QualityScore, "eikogram/svg/conform/quality_metrics/quality_score"
        autoload :ComplexityMetrics, "eikogram/svg/conform/quality_metrics/complexity_metrics"
        autoload :QualityResult, "eikogram/svg/conform/quality_metrics/quality_result"
        autoload :QualityReportFormatter,
                 "eikogram/svg/conform/quality_metrics/quality_report_formatter"
      end
    end
  end
end
