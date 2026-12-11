' Auditoria: divisão por zero com divisor texto "0", vazio, False, Empty de célula; precedência; efeito colateral.
'@dados A1 = 0
'@espera B1 = 11
'@espera B2 = 11
'@espera B3 = 11
'@espera B4 = 11
'@espera B5 = 13
'@espera C1 = 2.5
'@espera C2 = -5
'@espera C3 = 2.5
'@espera C4 = 1
'@espera C5 = 11
'@espera C6 = 11
Dim chamadas As Long
Function Dois() As Double
    chamadas = chamadas + 1
    Dois = 2
End Function
Sub Teste()
    Dim v As Variant, b As Boolean, x As Double, s As String
    On Error Resume Next
    v = "0"
    x = 10 / v
    Range("B1").Value = Err.Number
    Err.Clear
    b = False
    x = 10 / b
    Range("B2").Value = Err.Number
    Err.Clear
    x = 10 / Range("Z9").Value
    Range("B3").Value = Err.Number
    Err.Clear
    x = 10 / Range("A1").Value
    Range("B4").Value = Err.Number
    Err.Clear
    s = ""
    x = 10 / s
    Range("B5").Value = Err.Number
    Err.Clear
    On Error GoTo 0
    Range("C1").Value = 10 / 2 * 0.5
    Range("C2").Value = -10 / 2
    Range("C3").Value = 10 / 2 ^ 2
    x = 10 / Dois()
    Range("C4").Value = chamadas
    On Error Resume Next
    x = 1 / 0#
    Range("C5").Value = Err.Number
    Err.Clear
    x = 1 / -0
    Range("C6").Value = Err.Number
End Sub
