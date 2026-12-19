// Timings of the public C++ package on Windows, using the shared formula workload.
#include "mathml_motif.hpp"

#include <chrono>
#include <cmath>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <sstream>

namespace mm = mathml_motif;
using Clock = std::chrono::steady_clock;

static std::string json(const std::string &text) {
  std::ostringstream out;
  out << '"';
  for (unsigned char ch : text) {
    if (ch == '"' || ch == '\\') out << '\\' << static_cast<char>(ch);
    else if (ch < 32) out << "\\u00" << std::hex << std::setw(2) << std::setfill('0') << static_cast<unsigned>(ch) << std::dec;
    else out << static_cast<char>(ch);
  }
  out << '"';
  return out.str();
}

static long long cpu_nanoseconds() {
  FILETIME created{}, exited{}, kernel{}, user{};
  if (!GetThreadTimes(GetCurrentThread(), &created, &exited, &kernel, &user)) throw std::runtime_error("GetThreadTimes failed");
  const auto value = [](FILETIME time) {
    return (static_cast<unsigned long long>(time.dwHighDateTime) << 32) | time.dwLowDateTime;
  };
  return static_cast<long long>((value(kernel) + value(user)) * 100);
}

template <typename T>
static void array(std::ostream &out, const std::vector<T> &values) {
  out << '[';
  for (std::size_t i = 0; i < values.size(); ++i) {
    if (i) out << ',';
    out << values[i];
  }
  out << ']';
}

template <typename Work>
static void measure(std::ostream &out, const std::string &formula, const std::string &work,
                    const std::string &result, int count, int rounds, Work action) {
  for (int i = 0; i < std::max(count / 5, 1); ++i) action();
  std::vector<double> cpu, wall;
  std::vector<long long> calls;
  for (int round = 0; round < rounds; ++round) {
    const auto start_wall = Clock::now();
    const auto start_cpu = cpu_nanoseconds();
    for (int i = 0; i < count; ++i) action();
    cpu.push_back(static_cast<double>(cpu_nanoseconds() - start_cpu) / 1e6);
    wall.push_back(std::chrono::duration<double, std::milli>(Clock::now() - start_wall).count());
  }
  for (int i = 0; i < std::min(count, 1000); ++i) {
    const auto start = Clock::now();
    action();
    calls.push_back(std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now() - start).count());
  }
  out << "{\"thread\":\"main thread\",\"stackBytes\":0,\"formula\":" << json(formula)
      << ",\"work\":" << json(work) << ",\"result\":" << json(result) << ",\"cpuMilliseconds\":";
  array(out, cpu);
  out << ",\"wallMilliseconds\":";
  array(out, wall);
  out << ",\"callNanoseconds\":";
  array(out, calls);
  out << '}';
}

int main(int argc, char **argv) {
  try {
    if (argc != 5) throw std::runtime_error("usage: mathml_motif_probe FORMULAS FONT COUNT ROUNDS");
    const int count = std::stoi(argv[3]), rounds = std::stoi(argv[4]);
    if (count <= 0 || rounds <= 0) throw std::runtime_error("count and rounds must be positive");
    std::ifstream formulas(argv[1]);
    if (!formulas) throw std::runtime_error("cannot open formula workload");
    mm::Style style(20);
    style.font_file = argv[2];
    std::ostringstream report;
    report << "{\"platform\":\"Windows C++\",\"system\":\"Windows\",\"simulator\":{},\"fontSize\":20,\"count\":"
           << count << ",\"rounds\":" << rounds << ",\"rows\":[";
    std::string line;
    bool first = true;
    while (std::getline(formulas, line)) {
      const auto tab = line.find('\t');
      if (tab == std::string::npos) throw std::runtime_error("expected a tab in the workload");
      const auto name = line.substr(0, tab), markup = line.substr(tab + 1);
      const auto node = mm::Node::parse(markup);
      const mm::Layout layout(node, style);
      if (!first) report << ',';
      first = false;
      measure(report, name, "parse", node.name, count, rounds, [&] { (void)mm::Node::parse(markup); });
      std::ostringstream metrics;
      metrics << std::fixed << std::setprecision(3) << layout.width() << " wide, " << layout.ascent() << " above, " << layout.descent() << " below";
      report << ',';
      measure(report, name, "layout", metrics.str(), count, rounds, [&] { (void)mm::Layout(node, style); });
      report << ',';
      measure(report, name, "reading", mm::read(node).text, count, rounds, [&] { (void)mm::read(node); });
      const auto width = static_cast<std::uint32_t>(std::ceil(layout.width())) + 8;
      const auto height = static_cast<std::uint32_t>(std::ceil(layout.ascent() + layout.descent())) + 8;
      report << ',';
      measure(report, name, "render", std::to_string(width) + 'x' + std::to_string(height), count, rounds, [&] {
        (void)layout.render(width, height, 4, 4 + layout.ascent(), 1, mm::Color{1, 1, 1, 1});
      });
    }
    if (first) throw std::runtime_error("empty formula workload");
    std::cout << "PROBE_JSON " << report.str() << "]}\n";
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
}
