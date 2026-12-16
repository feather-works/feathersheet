' Do While Not IsEmpty com Offset andando a célula, Do … Loop Until e Do While <> "".
'@dados A1 = 5
'@dados A2 = 7
'@dados A3 = 9
'@espera C1 = 21
'@espera C2 = 3
'@espera C3 = 4
'@espera B3 = 18
Sub Teste()
    Dim c As Range, soma As Double, n As Long, i As Long
    Set c = Range("A1")
    Do While Not IsEmpty(c.Value)
        soma = soma + c.Value
        n = n + 1
        Set c = c.Offset(1, 0)
    Loop
    Range("C1").Value = soma
    Range("C2").Value = n
    i = 0
    Do
        i = i + 1
    Loop Until IsEmpty(Cells(i, 1))
    Range("C3").Value = i
    i = 1
    Do While Cells(i, 1).Value <> ""
        Cells(i, 2).Value = Cells(i, 1).Value * 2
        i = i + 1
    Loop
End Sub
