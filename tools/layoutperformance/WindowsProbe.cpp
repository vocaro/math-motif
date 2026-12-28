// Timings of the public C++ package on Windows, using the shared formula workload.
#include "math_motif.hpp"

#include <chrono>
#include <cmath>
#include <fstream>
#include <future>
#include <iomanip>
#include <iostream>
#include <sstream>

#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <d2d1.h>
#include <psapi.h>

namespace mm = math_motif;
using Clock = std::chrono::steady_clock;

static std::string markup_bytes(const std::string &text) {
  if (text.rfind("<?xml", 0) != 0 || text.find("encoding=\"ISO-8859-1\"") == std::string::npos) return text;
  const auto length = static_cast<int>(text.size());
  const int units = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), length, nullptr, 0);
  if (units <= 0) throw std::runtime_error("invalid UTF-8 workload");
  std::wstring wide(static_cast<std::size_t>(units), L'\0');
  if (MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text.data(), length, wide.data(), units) != units)
    throw std::runtime_error("cannot convert workload to UTF-16");
  std::string bytes;
  for (const auto character : wide) {
    if (character > 255) throw std::runtime_error("workload is not Latin-1");
    bytes.push_back(static_cast<char>(character));
  }
  return bytes;
}

static std::string json(const std::string &text) {
  std::ostringstream out;
  out << '"';
  for (char character : text) {
    const auto ch = static_cast<unsigned char>(character);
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

static std::string memory() {
  PROCESS_MEMORY_COUNTERS counters{};
  if (!GetProcessMemoryInfo(GetCurrentProcess(), &counters, static_cast<DWORD>(sizeof(counters)))) throw std::runtime_error("GetProcessMemoryInfo failed");
  return "{\"residentBytes\":" + std::to_string(counters.WorkingSetSize) +
         ",\"peakResidentBytes\":" + std::to_string(counters.PeakWorkingSetSize) + '}';
}

template <typename Work>
static auto first_call(Work action) {
  const auto start = Clock::now();
  auto result = action();
  const auto elapsed = std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now() - start).count();
  return std::make_pair(std::move(result), elapsed);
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
                    const std::string &result, long long first_call_time, int count, int rounds, Work action) {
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
      << ",\"work\":" << json(work) << ",\"result\":" << json(result) << ",\"firstCallNanoseconds\":" << first_call_time
      << ",\"cpuMilliseconds\":";
  array(out, cpu);
  out << ",\"wallMilliseconds\":";
  array(out, wall);
  out << ",\"callNanoseconds\":";
  array(out, calls);
  out << '}';
}

static void concurrent_layouts(std::ostream &out, const std::vector<mm::Node> &nodes, const mm::Style &style, int count) {
  std::vector<float> widths;
  for (const auto &node : nodes) widths.push_back(mm::Layout(node, style).width());
  const auto total = static_cast<std::size_t>(count) * nodes.size();
  out << '[';
  for (std::size_t workers : {1u, 4u}) {
    if (workers != 1) out << ',';
    const auto start = Clock::now();
    std::vector<std::future<void>> tasks;
    for (std::size_t worker = 0; worker < workers; ++worker) {
      tasks.push_back(std::async(std::launch::async, [&, worker] {
        for (std::size_t index = worker; index < total; index += workers) {
          const auto formula = index % nodes.size();
          if (mm::Layout(nodes[formula], style).width() != widths[formula]) throw std::runtime_error("concurrent layout changed");
        }
      }));
    }
    for (auto &task : tasks) task.get();
    out << "{\"workers\":" << workers << ",\"calls\":" << total << ",\"wallNanoseconds\":"
        << std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now() - start).count() << '}';
  }
  out << ']';
}

int main(int argc, char **argv) {
  try {
    if (argc != 5) throw std::runtime_error("usage: math_motif_probe FORMULAS FONT COUNT ROUNDS");
    const int count = std::stoi(argv[3]), rounds = std::stoi(argv[4]);
    if (count <= 0 || rounds <= 0) throw std::runtime_error("count and rounds must be positive");
    std::ifstream formulas(argv[1]);
    if (!formulas) throw std::runtime_error("cannot open formula workload");
    const auto before = memory();
    mm::Style style(20);
    style.font_file = argv[2];
    std::ostringstream report;
    report << "{\"platform\":\"Windows C++\",\"system\":\"Windows\",\"simulator\":{},\"fontSize\":20,\"count\":"
           << count << ",\"rounds\":" << rounds << ",\"rows\":[";
    std::string line;
    std::vector<mm::Node> nodes;
    bool first = true;
    while (std::getline(formulas, line)) {
      const auto tab = line.find('\t');
      if (tab == std::string::npos) throw std::runtime_error("expected a tab in the workload");
      const auto name = line.substr(0, tab), markup = markup_bytes(line.substr(tab + 1));
      const auto [node, parse_time] = first_call([&] { return mm::Node::parse(markup); });
      nodes.push_back(node);
      const auto [layout, layout_time] = first_call([&] { return mm::Layout(node, style); });
      if (!first) report << ',';
      first = false;
      measure(report, name, "parse", node.name, parse_time, count, rounds, [&] { (void)mm::Node::parse(markup); });
      std::ostringstream metrics;
      metrics << std::fixed << std::setprecision(3) << layout.width() << " wide, " << layout.ascent() << " above, " << layout.descent() << " below";
      report << ',';
      measure(report, name, "layout", metrics.str(), layout_time, count, rounds, [&] { (void)mm::Layout(node, style); });
      report << ',';
      const auto [reading, reading_time] = first_call([&] { return mm::read(node); });
      measure(report, name, "reading", reading.text, reading_time, count, rounds, [&] { (void)mm::read(node); });
      const auto width = static_cast<std::uint32_t>(std::ceil(layout.width())) + 8;
      const auto height = static_cast<std::uint32_t>(std::ceil(layout.ascent() + layout.descent())) + 8;
      report << ',';
      const auto render = [&] { return layout.render(width, height, 4, 4 + layout.ascent(), 1, mm::Color{1, 1, 1, 1}).size(); };
      const auto [pixels, render_time] = first_call(render);
      if (!pixels) throw std::runtime_error("empty rendering");
      measure(report, name, "render", std::to_string(width) + 'x' + std::to_string(height), render_time, count, rounds, render);
    }
    if (first) throw std::runtime_error("empty formula workload");
    report << "],\"memoryBefore\":" << before << ",\"concurrentLayouts\":";
    concurrent_layouts(report, nodes, style, count);
    report << ",\"memoryAfter\":" << memory() << '}';
    std::cout << "PROBE_JSON " << report.str() << '\n';
  } catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
}
