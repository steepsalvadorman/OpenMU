// Saca de las bibliotecas de C# del servidor los ejemplos con los que se compara el protocolo de Rust:
//   dotnet run migracion/vectores.cs <carpeta con MUnique.OpenMU.Network*.dll> migracion/vectores
// mensajes.jsonl: cada mensaje con contenido al azar, lo que lee C# en el y como lo vuelve a escribir.
// cifrado.jsonl: los mismos bytes antes y despues de cifrarlos.
#:property PublishAot=false
using System.Buffers;
using System.IO.Pipelines;
using System.Reflection;
using System.Text.Json;
using System.Text.RegularExpressions;

var carpeta = Path.GetFullPath(args[0]);
AppDomain.CurrentDomain.AssemblyResolve += (_, e) =>
    File.Exists(Path.Combine(carpeta, new AssemblyName(e.Name).Name + ".dll")) ? Assembly.LoadFrom(Path.Combine(carpeta, new AssemblyName(e.Name).Name + ".dll")) : null;
var paquetes = Assembly.LoadFrom(Path.Combine(carpeta, "MUnique.OpenMU.Network.Packets.dll"));
var red = Assembly.LoadFrom(Path.Combine(carpeta, "MUnique.OpenMU.Network.dll"));
var azar = new Random(20261231);
var opciones = new JsonSerializerOptions { Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

using (var salida = new StreamWriter(Path.Combine(args[1], "mensajes.jsonl")) { NewLine = "\n" })
{
    foreach (var t in paquetes.GetTypes().Where(t => t.IsValueType && !t.IsByRefLike && !t.IsNested && t.GetProperty("HeaderType") != null).OrderBy(t => t.FullName, StringComparer.Ordinal))
    {
        if (Regex.IsMatch(t.Name, "0(75|95|97)[a-z]?$")) continue;
        var metodo = typeof(Caso).GetMethod("Sacar")!.MakeGenericMethod(t);
        foreach (var ascii in new[] { true, false })
            if (metodo.Invoke(null, [azar, ascii]) is { } caso) salida.WriteLine(JsonSerializer.Serialize(caso, opciones));
    }
}

using (var salida = new StreamWriter(Path.Combine(args[1], "cifrado.jsonl")) { NewLine = "\n" })
{
    var simple = red.GetType("MUnique.OpenMU.Network.SimpleModulus.PipelinedSimpleModulusEncryptor")!;
    var xor = red.GetType("MUnique.OpenMU.Network.Xor.PipelinedXor32Encryptor")!;
    foreach (var (sentido, clave) in new[] { ("cliente", "DefaultClientKey"), ("servidor", "DefaultServerKey") })
    {
        var tubo = new Pipe();
        var cifra = Activator.CreateInstance(simple, tubo.Writer, simple.GetField(clave)!.GetValue(null))!;
        var entrada = (PipeWriter)simple.GetProperty("Writer")!.GetValue(cifra)!;
        if (sentido == "cliente") entrada = (PipeWriter)xor.GetProperty("Writer")!.GetValue(Activator.CreateInstance(xor, entrada)!)!;
        for (var i = 0; i < 300; i++)
        {
            var largo = azar.Next(4, i % 10 == 0 ? 900 : 170);
            var corto = largo < 171;
            var p = new byte[largo];
            azar.NextBytes(p);
            p[0] = (byte)((corto ? 0xC1 : 0xC2) + (i % 3 == 0 ? 0 : 2));
            if (corto) p[1] = (byte)largo; else { p[1] = (byte)(largo >> 8); p[2] = (byte)largo; }
            await entrada.WriteAsync(p);
            var cifrado = new List<byte>();
            do
            {
                var r = await tubo.Reader.ReadAsync();
                cifrado.AddRange(r.Buffer.ToArray());
                tubo.Reader.AdvanceTo(r.Buffer.End);
            }
            while (cifrado.Count < 3 || cifrado.Count < ((cifrado[0] & 1) == 1 ? cifrado[1] : (cifrado[1] << 8) + cifrado[2]));
            salida.WriteLine(JsonSerializer.Serialize(new { sentido, claro = Convert.ToHexString(p), cifrado = Convert.ToHexString(cifrado.ToArray()) }));
        }
    }
}

delegate Span<byte> LeerBytes<T>(ref T mensaje);

static class Caso
{
    public static object? Sacar<T>(Random azar, bool ascii) where T : struct
    {
        var t = typeof(T);
        var largo = t.GetProperty("Length", BindingFlags.Static | BindingFlags.Public)?.GetValue(null) is int l ? l : ((byte)t.GetProperty("HeaderType")!.GetValue(null)! & 1) == 1 ? 180 + azar.Next(60) : 400 + azar.Next(40);
        var datos = new byte[largo];
        for (var i = 0; i < largo; i++) datos[i] = (byte)(ascii ? azar.Next(0x21, 0x7F) : azar.Next(256));
        datos[^1] = 0;
        var nuevo = t.GetConstructor([typeof(Memory<byte>)]);
        if (nuevo is null) return null;
        var origen = (T)nuevo.Invoke([new Memory<byte>(datos)]);
        var copia = new byte[largo];
        var destino = (T)nuevo.Invoke([new Memory<byte>(copia)]);
        var campos = new SortedDictionary<string, string>(StringComparer.Ordinal);
        foreach (var p in t.GetProperties(BindingFlags.Instance | BindingFlags.Public).Where(p => p.Name != "Header" && p.GetIndexParameters().Length == 0))
        {
            try
            {
                if (p.PropertyType == typeof(Span<byte>))
                {
                    var leer = p.GetMethod!.CreateDelegate<LeerBytes<T>>();
                    var bytes = leer(ref origen);
                    campos[p.Name] = Convert.ToHexString(bytes);
                    bytes.CopyTo(leer(ref destino));
                    continue;
                }

                var v = p.GetValue(origen)!;
                campos[p.Name] = v switch
                {
                    bool b => b ? "true" : "false",
                    float f => BitConverter.SingleToUInt32Bits(f).ToString(),
                    double d => BitConverter.DoubleToUInt64Bits(d).ToString(),
                    Enum e => Convert.ToInt64(e).ToString(),
                    _ => v.ToString()!,
                };
                if (p.CanWrite) { object caja = destino; p.SetValue(caja, v); }
            }
            catch (TargetInvocationException) { }
        }

        return new { espacio = t.Namespace!.Split('.')[^1], nombre = t.Name, ascii, datos = Convert.ToHexString(datos), campos, escrito = Convert.ToHexString(copia) };
    }
}
